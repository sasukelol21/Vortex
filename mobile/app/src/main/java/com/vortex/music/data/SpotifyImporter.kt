package com.vortex.music.data

import com.vortex.music.model.TrackItem
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.abs

data class ImportResult(
    val title: String,
    val tracks: List<TrackItem>,
    val isSingleTrack: Boolean = false,
)

private data class SpotifySourceRow(
    val title: String,
    val artists: List<String>,
    val album: String = "",
    val durationMs: Long = 0L,
)

private enum class SpotifyKind(val path: String) {
    Playlist("playlist"),
    Album("album"),
    Track("track"),
}

private data class SpotifyParsedLink(
    val kind: SpotifyKind,
    val id: String,
)

class SpotifyImporter(private val innertube: InnertubeClient) {
    private val json = Json { ignoreUnknownKeys = true }
    private val jsonMedia = "application/json; charset=utf-8".toMediaType()
    private val ua =
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"

    private val http = OkHttpClient.Builder()
        .connectTimeout(12, TimeUnit.SECONDS)
        .readTimeout(20, TimeUnit.SECONDS)
        .followRedirects(true)
        .build()

    fun looksLikeImportableUrl(raw: String): Boolean {
        val url = extractFirstUrl(raw) ?: return false
        val lower = url.lowercase()
        return lower.contains("open.spotify.com/") ||
            lower.contains("play.spotify.com/") ||
            lower.contains("spotify.link/") ||
            lower.contains("spoti.fi/") ||
            ((lower.contains("youtube.com/playlist") || lower.contains("music.youtube.com/playlist")) &&
                lower.contains("list="))
    }

    suspend fun importUrl(
        rawInput: String,
        onProgress: (done: Int, total: Int, label: String) -> Unit,
    ): Result<ImportResult> = withContext(Dispatchers.IO) {
        val initialUrl = extractFirstUrl(rawInput)
            ?: return@withContext Result.failure(IllegalArgumentException("Pega un enlace válido de Spotify o YouTube"))

        // Resolve short links (spotify.link / spoti.fi)
        val resolvedUrl = if (initialUrl.contains("spotify.link", true) || initialUrl.contains("spoti.fi", true)) {
            resolveRedirect(initialUrl) ?: initialUrl
        } else {
            initialUrl
        }

        // 1. Check YouTube / YouTube Music playlist
        val ytListId = extractYtPlaylistId(resolvedUrl)
        if (ytListId != null) {
            onProgress(0, 0, "Leyendo playlist de YouTube…")
            val browseId = if (ytListId.startsWith("VL")) ytListId else "VL$ytListId"
            val page = innertube.fetchAlbumOrPlaylist(browseId, "Playlist importada", null)
            if (page.tracks.isEmpty()) {
                return@withContext Result.failure(IllegalStateException("La playlist de YouTube está vacía o es privada"))
            }
            return@withContext Result.success(
                ImportResult(
                    title = page.title.ifBlank { "Playlist de YouTube" },
                    tracks = page.tracks,
                    isSingleTrack = false,
                )
            )
        }

        // 2. Parse Spotify link (playlist, album, or single track)
        val spLink = parseSpotifyLink(resolvedUrl)
            ?: return@withContext Result.failure(IllegalArgumentException("Enlace de Spotify no reconocido (usa playlist, álbum o canción)"))

        onProgress(0, 0, "Leyendo datos de Spotify…")
        val embedUrl = "https://open.spotify.com/embed/${spLink.kind.path}/${spLink.id}"
        val html = fetchText(embedUrl)
            ?: return@withContext Result.failure(IllegalStateException("No se pudo conectar con Spotify"))

        val nextData = extractNextData(html)
            ?: return@withContext Result.failure(IllegalStateException("No se pudo leer la página de Spotify"))

        val pageProps = nextData["props"]?.jsonObject?.get("pageProps")?.jsonObject
            ?: return@withContext Result.failure(IllegalStateException("Respuesta inesperada de Spotify"))

        val status = pageProps["status"]?.jsonPrimitive?.longOrNull
        if (status == 404L || status == 410L) {
            return@withContext Result.failure(IllegalStateException("La playlist de Spotify es privada o no existe"))
        }

        val entity = pageProps["state"]?.jsonObject?.get("data")?.jsonObject?.get("entity")?.jsonObject
            ?: return@withContext Result.failure(IllegalStateException("La playlist es privada o no contiene pistas"))

        if (spLink.kind == SpotifyKind.Track) {
            val title = entity["name"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
            val artists = entity["artists"]?.jsonArray.orEmpty()
                .mapNotNull { it.jsonObject["name"]?.jsonPrimitive?.contentOrNull?.trim() }
                .filter { it.isNotEmpty() }
            val durMs = entity["duration"]?.jsonPrimitive?.longOrNull ?: 0L
            if (title.isEmpty()) {
                return@withContext Result.failure(IllegalStateException("No se encontró la canción en Spotify"))
            }
            onProgress(0, 1, title)
            val matched = matchRow(SpotifySourceRow(title, artists, "", durMs))
                ?: return@withContext Result.failure(IllegalStateException("No se encontró «$title» en YouTube Music"))
            return@withContext Result.success(
                ImportResult(title = title, tracks = listOf(matched), isSingleTrack = true)
            )
        }

        val label = entity["name"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
            .ifBlank { if (spLink.kind == SpotifyKind.Album) "Álbum de Spotify" else "Playlist de Spotify" }
        val albumName = if (spLink.kind == SpotifyKind.Album) label else ""
        val trackList = entity["trackList"]?.jsonArray.orEmpty()

        val rows = mutableListOf<SpotifySourceRow>()
        for (el in trackList) {
            val t = el.jsonObject
            val et = t["entityType"]?.jsonPrimitive?.contentOrNull
            if (et != null && et != "track") continue
            val title = t["title"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
            if (title.isEmpty()) continue
            val subtitle = t["subtitle"]?.jsonPrimitive?.contentOrNull.orEmpty()
            val artists = subtitle.split(",\u00A0").map { it.trim() }.filter { it.isNotEmpty() }
            val dur = t["duration"]?.jsonPrimitive?.longOrNull ?: 0L
            rows.add(SpotifySourceRow(title, artists, albumName, dur))
        }

        // If playlist/album has >100 tracks, paginate via Spotify anonymous partner query!
        val accessToken = pageProps["state"]?.jsonObject?.get("settings")?.jsonObject
            ?.get("session")?.jsonObject?.get("accessToken")?.jsonPrimitive?.contentOrNull
        if (trackList.size >= 100 && !accessToken.isNullOrBlank()) {
            var offset = trackList.size
            for (pageIdx in 0 until 6) { // up to ~700 tracks safely
                val more = fetchPartnerPage(spLink, offset, accessToken, albumName) ?: break
                if (more.first.isEmpty()) break
                rows.addAll(more.first)
                offset += more.second
                if (offset >= more.third || more.second == 0) break
            }
        }

        if (rows.isEmpty()) {
            return@withContext Result.failure(IllegalStateException("La playlist de Spotify no tiene canciones públicas"))
        }

        // Match Spotify tracks concurrently against YouTube Music (5 at a time for fast imports!)
        val total = rows.size
        val completed = AtomicInteger(0)
        val sem = Semaphore(5)
        onProgress(0, total, label)

        val matchedTracks = coroutineScope {
            rows.mapIndexed { idx, row ->
                async(Dispatchers.IO) {
                    sem.withPermit {
                        val hit = matchRow(row)
                        val c = completed.incrementAndGet()
                        onProgress(c, total, label)
                        idx to hit
                    }
                }
            }.awaitAll()
                .sortedBy { it.first }
                .mapNotNull { it.second }
                .distinctBy { it.id }
        }

        if (matchedTracks.isEmpty()) {
            return@withContext Result.failure(IllegalStateException("No se pudieron emparejar canciones de «$label»"))
        }

        Result.success(ImportResult(title = label, tracks = matchedTracks, isSingleTrack = false))
    }

    private suspend fun matchRow(row: SpotifySourceRow): TrackItem? {
        val artistStr = row.artists.joinToString(" ")
        val query = if (artistStr.isNotBlank()) "${row.title} $artistStr" else row.title
        val results = innertube.search(query).songs
        if (results.isEmpty()) return null

        val normTitle = normalize(row.title)
        val normArtists = row.artists.map { normalize(it) }.filter { it.isNotEmpty() }

        return results.maxByOrNull { cand ->
            var score = 0
            val ct = normalize(cand.title)
            val ca = normalize(cand.artist)
            if (ct == normTitle) score += 60
            else if (ct.contains(normTitle) || normTitle.contains(ct)) score += 35

            if (normArtists.any { a -> ca.contains(a) || a.contains(ca) }) score += 40
            if (row.durationMs > 0L && cand.durationMs > 0L) {
                val diff = abs(row.durationMs - cand.durationMs)
                when {
                    diff <= 4_000L -> score += 25
                    diff <= 10_000L -> score += 12
                    diff > 45_000L -> score -= 25
                }
            }
            if (ct.contains("karaoke") || ct.contains("8d") || ct.contains("slowed")) {
                if (!normTitle.contains("karaoke") && !normTitle.contains("slowed")) score -= 30
            }
            score
        }
    }

    private fun fetchPartnerPage(
        link: SpotifyParsedLink,
        offset: Int,
        token: String,
        albumFallback: String,
    ): Triple<List<SpotifySourceRow>, Int, Int>? {
        val uri = "spotify:${link.kind.path}:${link.id}"
        val isPl = link.kind == SpotifyKind.Playlist
        val opName = if (isPl) "fetchPlaylistContents" else "queryAlbumTracks"
        val hash = if (isPl) {
            "21ea11a6ac75a5f3e01fd365d29c18e0a4a8b7dc09f89bbb5d73910190c6acaf"
        } else {
            "0b6ce3511e1b02e4a40fa95440f992acbe85080eb308af9194322d708fc1914f"
        }

        val payload = buildJsonObject {
            putJsonObject("variables") {
                put("uri", uri)
                put("offset", offset)
                put("limit", 100)
                if (!isPl) put("locale", "")
            }
            put("operationName", opName)
            putJsonObject("extensions") {
                putJsonObject("persistedQuery") {
                    put("version", 1)
                    put("sha256Hash", hash)
                }
            }
        }

        val req = Request.Builder()
            .url("https://api-partner.spotify.com/pathfinder/v2/query")
            .header("Authorization", "Bearer $token")
            .header("User-Agent", ua)
            .post(payload.toString().toRequestBody(jsonMedia))
            .build()

        return try {
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return null
                val raw = resp.body?.string() ?: return null
                val root = json.parseToJsonElement(raw).jsonObject
                val content = if (isPl) {
                    root["data"]?.jsonObject?.get("playlistV2")?.jsonObject?.get("content")?.jsonObject
                } else {
                    root["data"]?.jsonObject?.get("albumUnion")?.jsonObject?.get("tracksV2")?.jsonObject
                } ?: return null

                val items = content["items"]?.jsonArray ?: return null
                val total = content["totalCount"]?.jsonPrimitive?.longOrNull?.toInt() ?: items.size
                val out = mutableListOf<SpotifySourceRow>()
                for (entryEl in items) {
                    val entry = entryEl.jsonObject
                    val track = if (isPl) {
                        val d = entry["itemV2"]?.jsonObject?.get("data")?.jsonObject
                        if (d?.get("__typename")?.jsonPrimitive?.contentOrNull == "Track") d else null
                    } else {
                        entry["track"]?.jsonObject
                    } ?: continue

                    val title = track["name"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
                    if (title.isEmpty()) continue
                    val artists = track["artists"]?.jsonObject?.get("items")?.jsonArray.orEmpty()
                        .mapNotNull { it.jsonObject["profile"]?.jsonObject?.get("name")?.jsonPrimitive?.contentOrNull?.trim() }
                        .filter { it.isNotEmpty() }
                    val dur = track["trackDuration"]?.jsonObject?.get("totalMilliseconds")?.jsonPrimitive?.longOrNull
                        ?: track["duration"]?.jsonObject?.get("totalMilliseconds")?.jsonPrimitive?.longOrNull
                        ?: 0L
                    val alb = albumFallback.ifBlank {
                        track["albumOfTrack"]?.jsonObject?.get("name")?.jsonPrimitive?.contentOrNull.orEmpty()
                    }
                    out.add(SpotifySourceRow(title, artists, alb, dur))
                }
                Triple(out, items.size, total)
            }
        } catch (_: Throwable) {
            null
        }
    }

    private fun parseSpotifyLink(url: String): SpotifyParsedLink? {
        val clean = url.trim().removePrefix("https://").removePrefix("http://")
        val slash = clean.indexOf('/')
        if (slash < 0) return null
        val host = clean.substring(0, slash).lowercase()
        if (host != "open.spotify.com" && host != "play.spotify.com") return null
        val path = clean.substring(slash + 1).substringBefore('?').substringBefore('#')
        val parts = path.split('/').filter { it.isNotEmpty() }.toMutableList()
        if (parts.firstOrNull()?.startsWith("intl-") == true) parts.removeAt(0)
        if (parts.firstOrNull() == "embed") parts.removeAt(0)
        if (parts.size < 2) return null
        val kind = when (parts[0]) {
            "playlist" -> SpotifyKind.Playlist
            "album" -> SpotifyKind.Album
            "track" -> SpotifyKind.Track
            else -> return null
        }
        val id = parts[1]
        if (id.length != 22 || !id.all { it.isLetterOrDigit() }) return null
        return SpotifyParsedLink(kind, id)
    }

    private fun extractYtPlaylistId(url: String): String? {
        if (!url.contains("youtube.com", true)) return null
        val m = Regex("[?&]list=([A-Za-z0-9_-]{10,})").find(url) ?: return null
        return m.groupValues[1]
    }

    private fun extractFirstUrl(text: String): String? {
        val m = Regex("https?://\\S+").find(text.trim()) ?: return null
        return m.value.trimEnd('.', ',', ')', ']', '"', '\'')
    }

    private fun resolveRedirect(url: String): String? = try {
        val req = Request.Builder().url(url).header("User-Agent", ua).get().build()
        http.newCall(req).execute().use { it.request.url.toString() }
    } catch (_: Throwable) {
        null
    }

    private fun fetchText(url: String): String? = try {
        val req = Request.Builder().url(url).header("User-Agent", ua).get().build()
        http.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) null else resp.body?.string()
        }
    } catch (_: Throwable) {
        null
    }

    private fun extractNextData(html: String): JsonObject? {
        val idx = html.indexOf("<script id=\"__NEXT_DATA__\"")
        if (idx < 0) return null
        val open = html.indexOf('>', idx)
        if (open < 0) return null
        val close = html.indexOf("</script>", open + 1)
        if (close < 0) return null
        return try {
            json.parseToJsonElement(html.substring(open + 1, close)).jsonObject
        } catch (_: Throwable) {
            null
        }
    }

    private fun normalize(s: String): String =
        s.lowercase().replace(Regex("[^\\p{L}\\p{Nd}\\s]"), " ").replace(Regex("\\s+"), " ").trim()
}
