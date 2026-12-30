package com.vortex.music.data

import com.vortex.music.model.TrackItem
import com.vortex.music.model.TrackSource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import java.net.URLEncoder
import java.util.concurrent.TimeUnit

data class SoundCloudStream(
    val url: String,
    val isHls: Boolean,
    val durationMs: Long?,
    val userAgent: String,
)

class SoundCloudClient {
    companion object {
        private const val UA =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36"
    }

    private val http = OkHttpClient.Builder()
        .connectTimeout(5, TimeUnit.SECONDS)
        .readTimeout(6, TimeUnit.SECONDS)
        .followRedirects(true)
        .build()

    private val scHosts = setOf("soundcloud.com", "www.soundcloud.com", "m.soundcloud.com", "on.soundcloud.com")

    fun normalizeSoundCloudUrl(raw: String): String? {
        val trimmed = raw.trim()
        if (trimmed.isEmpty() || trimmed.any { it.isWhitespace() }) return null
        val candidate = when {
            trimmed.startsWith("https://", ignoreCase = true) -> "https://" + trimmed.substring(8)
            trimmed.startsWith("http://", ignoreCase = true) -> "https://" + trimmed.substring(7)
            trimmed.contains("://") -> return null
            else -> "https://$trimmed"
        }
        val parsed = candidate.toHttpUrlOrNull() ?: return null
        if (parsed.scheme != "https" || parsed.host.lowercase() !in scHosts) return null
        if (parsed.encodedPath.isBlank() || parsed.encodedPath == "/") return null
        return parsed.toString()
    }

    fun isSoundCloudUrl(raw: String): Boolean = normalizeSoundCloudUrl(raw) != null

    private val json = Json { ignoreUnknownKeys = true }

    @Volatile
    private var cachedClientId: String? = null

    @Volatile
    private var cachedAtMs: Long = 0L

    private fun enc(s: String): String = URLEncoder.encode(s, "UTF-8")

    private fun httpGet(url: String): String? {
        return try {
            val req = Request.Builder()
                .url(url)
                .header("User-Agent", UA)
                .get()
                .build()
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return null
                resp.body?.string()
            }
        } catch (_: Throwable) {
            null
        }
    }

    private fun getClientId(): String? {
        val now = System.currentTimeMillis()
        cachedClientId?.let { cid ->
            if (now - cachedAtMs < 12 * 3600_000L) return cid
        }
        val html = httpGet("https://soundcloud.com") ?: return null
        val scriptRegex = Regex("""https://a-v2\.sndcdn\.com/assets/[^"']+\.js""")
        val scripts = scriptRegex.findAll(html).map { it.value }.toList()
        val cidRegex = Regex("""client_id\s*[:=]\s*["']([A-Za-z0-9]{20,48})["']""")
        for (jsUrl in scripts.asReversed().take(6)) {
            val js = httpGet(jsUrl) ?: continue
            val hit = cidRegex.find(js)?.groupValues?.getOrNull(1)
            if (!hit.isNullOrBlank()) {
                cachedClientId = hit
                cachedAtMs = now
                return hit
            }
        }
        return null
    }

    suspend fun searchTracks(query: String, limit: Int = 15): List<TrackItem> = withContext(Dispatchers.IO) {
        val trimmed = query.trim()
        if (trimmed.isEmpty()) return@withContext emptyList()
        val cid = getClientId() ?: return@withContext emptyList()
        val url = "https://api-v2.soundcloud.com/search/tracks?q=${enc(trimmed)}&client_id=${enc(cid)}&limit=$limit"
        val body = httpGet(url) ?: return@withContext emptyList()
        try {
            val root = json.parseToJsonElement(body).jsonObject
            val col = root["collection"]?.jsonArray ?: return@withContext emptyList()
            val full = mutableListOf<TrackItem>()
            val snipped = mutableListOf<TrackItem>()
            for (el in col) {
                val obj = el.jsonObject
                val tr = parseTrack(obj) ?: continue
                val policy = obj["policy"]?.jsonPrimitive?.content ?: ""
                val isPreview = policy.equals("SNIP", ignoreCase = true) ||
                    obj["monetization_model"]?.jsonPrimitive?.content == "SUB_HIGH_TIER"
                if (isPreview) snipped.add(tr) else full.add(tr)
            }
            (full + snipped).take(limit)
        } catch (_: Throwable) {
            emptyList()
        }
    }

    suspend fun resolveAudioStream(trackId: String): SoundCloudStream? = withContext(Dispatchers.IO) {
        val numId = trackId.removePrefix("sc:").filter { it.isLetterOrDigit() }
        if (numId.isEmpty()) return@withContext null
        val cid = getClientId() ?: return@withContext null
        val body = httpGet("https://api-v2.soundcloud.com/tracks/$numId?client_id=${enc(cid)}")
            ?: return@withContext null
        try {
            val v = json.parseToJsonElement(body).jsonObject
            val trackAuth = v["track_authorization"]?.jsonPrimitive?.content.orEmpty()
            val durMs = v["full_duration"]?.jsonPrimitive?.longOrNull
                ?: v["duration"]?.jsonPrimitive?.longOrNull
            val transcodings = v["media"]?.jsonObject?.get("transcodings")?.jsonArray
                ?: return@withContext null

            data class Candidate(val rank: Int, val isHls: Boolean, val url: String)
            val candidates = mutableListOf<Candidate>()
            for (tcEl in transcodings) {
                val tc = tcEl.jsonObject
                val fmt = tc["format"]?.jsonObject ?: continue
                val proto = fmt["protocol"]?.jsonPrimitive?.content.orEmpty()
                val mime = fmt["mime_type"]?.jsonPrimitive?.content.orEmpty()
                val snipped = tc["snipped"]?.jsonPrimitive?.booleanOrNull == true
                val tcUrl = tc["url"]?.jsonPrimitive?.content ?: continue
                if (!tcUrl.startsWith("https://api-v2.soundcloud.com/")) continue
                val baseRank = when {
                    proto == "progressive" && mime.contains("mpeg") -> 0
                    proto == "hls" && mime.contains("mp4") -> 1
                    proto == "hls" && mime.contains("mpeg") -> 2
                    else -> continue
                }
                candidates.add(
                    Candidate(
                        rank = if (snipped) baseRank + 10 else baseRank,
                        isHls = proto == "hls",
                        url = tcUrl,
                    )
                )
            }
            candidates.sortBy { it.rank }

            for (cand in candidates) {
                val sep = if (cand.url.contains('?')) '&' else '?'
                val authPart = if (trackAuth.isNotEmpty()) "&track_authorization=${enc(trackAuth)}" else ""
                val resolveUrl = "${cand.url}${sep}client_id=${enc(cid)}$authPart"
                val rBody = httpGet(resolveUrl) ?: continue
                val streamUrl = runCatching {
                    json.parseToJsonElement(rBody).jsonObject["url"]?.jsonPrimitive?.content
                }.getOrNull()
                if (!streamUrl.isNullOrBlank() && streamUrl.startsWith("https://")) {
                    return@withContext SoundCloudStream(
                        url = streamUrl,
                        isHls = cand.isHls,
                        durationMs = durMs,
                        userAgent = UA,
                    )
                }
            }
            null
        } catch (_: Throwable) {
            null
        }
    }

    suspend fun resolveUrl(rawUrl: String): Pair<String, List<TrackItem>>? = withContext(Dispatchers.IO) {
        val safeUrl = normalizeSoundCloudUrl(rawUrl) ?: return@withContext null
        val cid = getClientId() ?: return@withContext null
        val body = httpGet("https://api-v2.soundcloud.com/resolve?url=${enc(safeUrl)}&client_id=${enc(cid)}")
            ?: return@withContext null
        try {
            val v = json.parseToJsonElement(body).jsonObject
            when (v["kind"]?.jsonPrimitive?.content) {
                "track" -> parseTrack(v)?.let { it.title to listOf(it) }
                "playlist" -> {
                    val title = v["title"]?.jsonPrimitive?.content ?: "SoundCloud Playlist"
                    val list = v["tracks"]?.jsonArray?.mapNotNull { parseTrack(it.jsonObject) }.orEmpty()
                    if (list.isNotEmpty()) title to list else null
                }
                else -> null
            }
        } catch (_: Throwable) {
            null
        }
    }

    private fun parseTrack(obj: JsonObject): TrackItem? {
        val id = obj["id"]?.jsonPrimitive?.longOrNull ?: return null
        val title = obj["title"]?.jsonPrimitive?.content?.trim().orEmpty()
        if (title.isEmpty()) return null
        val user = obj["user"]?.jsonObject
        val artist = user?.get("username")?.jsonPrimitive?.content?.trim().takeUnless { it.isNullOrBlank() }
            ?: "SoundCloud"
        val durMs = obj["full_duration"]?.jsonPrimitive?.longOrNull
            ?: obj["duration"]?.jsonPrimitive?.longOrNull
            ?: 0L
        val rawCover = obj["artwork_url"]?.jsonPrimitive?.content?.takeUnless { it == "null" || it.isBlank() }
            ?: user?.get("avatar_url")?.jsonPrimitive?.content?.takeUnless { it == "null" || it.isBlank() }
        val cover = rawCover?.replace("-large.", "-t500x500.")
        return TrackItem(
            id = "sc:$id",
            title = title,
            artist = artist,
            album = "SoundCloud",
            durationMs = durMs,
            source = TrackSource.SoundCloud,
            coverUrl = cover,
        )
    }
}
