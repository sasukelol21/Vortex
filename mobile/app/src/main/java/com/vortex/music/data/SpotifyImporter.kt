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
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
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

    private val spotifyShortHosts = setOf("spotify.link", "spoti.fi")
    private val spotifyHosts = setOf("open.spotify.com", "play.spotify.com") + spotifyShortHosts
    private val youtubeHosts = setOf("youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com")

    private fun isAllowedHost(url: String, hosts: Set<String>): Boolean {
        val parsed = url.toHttpUrlOrNull() ?: return false
        return parsed.scheme == "https" && parsed.host.lowercase() in hosts
    }

    fun looksLikeImportableUrl(raw: String): Boolean {
        val url = extractFirstUrl(raw) ?: return false
        if (isAllowedHost(url, spotifyHosts)) return true
        val parsed = url.toHttpUrlOrNull() ?: return false
        return parsed.scheme == "https" &&
            parsed.host.lowercase() in youtubeHosts &&
            parsed.encodedPath.contains("/playlist") &&
            !parsed.queryParameter("list").isNullOrBlank()
    }

    suspend fun importUrl(
        rawInput: String,
        onProgress: (done: Int, total: Int, label: String) -> Unit,
    ): Result<ImportResult> = withContext(Dispatchers.IO) {
        val initialUrl = extractFirstUrl(rawInput)
            ?: return@withContext Result.failure(IllegalArgumentException("Pega un enlace válido de Spotify o YouTube"))

        // Resolve short links ONLY for official Spotify shortener hosts over HTTPS
        val resolvedUrl = if (isAllowedHost(initialUrl, spotifyShortHosts)) {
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
        val fallbackCover = entity["visualIdentity"]?.jsonObject?.get("image")?.jsonArray
            ?.firstOrNull()?.jsonObject?.get("url")?.jsonPrimitive?.contentOrNull
            ?: entity["coverArt"]?.jsonObject?.get("sources")?.jsonArray
                ?.firstOrNull()?.jsonObject?.get("url")?.jsonPrimitive?.contentOrNull
        val accessToken = pageProps["state"]?.jsonObject?.get("settings")?.jsonObject
            ?.get("session")?.jsonObject?.get("accessToken")?.jsonPrimitive?.contentOrNull

        // Fast parallel Pathfinder v2 path for Spotify playlists: loads up to 2,000 tracks in ~4 seconds
        // with HD covers & exact durations (audio resolved lazily on-the-fly when played!).
        if (spLink.kind == SpotifyKind.Playlist && !accessToken.isNullOrBlank()) {
            val fastTracks = fetchPlaylistViaPathfinderV2(spLink.id, label, fallbackCover, accessToken, onProgress)
            if (fastTracks.isNotEmpty()) {
                return@withContext Result.success(
                    ImportResult(title = label, tracks = fastTracks, isSingleTrack = false)
                )
            }
        }

        val trackList = entity["trackList"]?.jsonArray.orEmpty()
        val lazyTracks = mutableListOf<TrackItem>()
        for (el in trackList) {
            val t = el.jsonObject
            val et = t["entityType"]?.jsonPrimitive?.contentOrNull
            if (et != null && et != "track") continue
            val title = t["title"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
            if (title.isEmpty()) continue
            val subtitle = t["subtitle"]?.jsonPrimitive?.contentOrNull.orEmpty()
                .replace(",\u00A0", ", ").ifBlank { "Spotify" }
            val uri = t["uri"]?.jsonPrimitive?.contentOrNull.orEmpty()
            val spId = uri.substringAfterLast(':', "")
            val dur = t["duration"]?.jsonPrimitive?.longOrNull ?: 0L
            val tid = if (spId.isNotBlank()) "sp:$spId" else "sp:${(subtitle + title).hashCode()}"
            lazyTracks.add(
                TrackItem(
                    id = tid,
                    title = title,
                    artist = subtitle,
                    album = albumName.ifBlank { label },
                    durationMs = dur,
                    coverUrl = fallbackCover,
                )
            )
        }

        if (lazyTracks.isEmpty()) {
            return@withContext Result.failure(IllegalStateException("La playlist de Spotify no tiene canciones públicas"))
        }

        Result.success(ImportResult(title = label, tracks = lazyTracks.distinctBy { it.id }, isSingleTrack = false))
    }

    private suspend fun fetchPlaylistViaPathfinderV2(
        playlistId: String,
        playlistTitle: String,
        fallbackCover: String?,
        accessToken: String,
        onProgress: (done: Int, total: Int, label: String) -> Unit,
    ): List<TrackItem> = coroutineScope {
        val hash = "a65e12194ed5fc443a1cdebed5fabe33ca5b07b987185d63c72483867ad13cb4"
        fun fetchPage(offset: Int): Pair<Int, List<TrackItem>>? {
            return try {
                val body = buildJsonObject {
                    put("operationName", "fetchPlaylistContents")
                    putJsonObject("variables") {
                        put("uri", "spotify:playlist:$playlistId")
                        put("offset", offset)
                        put("limit", 300)
                    }
                    putJsonObject("extensions") {
                        putJsonObject("persistedQuery") {
                            put("version", 1)
                            put("sha256Hash", hash)
                        }
                    }
                }
                val req = Request.Builder()
                    .url("https://api-partner.spotify.com/pathfinder/v2/query")
                    .header("Authorization", "Bearer $accessToken")
                    .header("app-platform", "WebPlayer")
                    .header("User-Agent", ua)
                    .post(body.toString().toRequestBody(jsonMedia))
                    .build()
                http.newCall(req).execute().use { resp ->
                    if (!resp.isSuccessful) return null
                    val raw = resp.body?.string() ?: return null
                    val root = json.parseToJsonElement(raw).jsonObject
                    val content = root["data"]?.jsonObject?.get("playlistV2")?.jsonObject
                        ?.get("content")?.jsonObject ?: return null
                    val total = (content["totalCount"]?.jsonPrimitive?.longOrNull?.toInt() ?: 0).coerceAtMost(2000)
                    val items = content["items"]?.jsonArray.orEmpty()
                    val parsed = mutableListOf<TrackItem>()
                    for (it in items) {
                        val data = it.jsonObject["itemV2"]?.jsonObject?.get("data")?.jsonObject ?: continue
                        val name = data["name"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
                        if (name.isEmpty()) continue
                        val uri = data["uri"]?.jsonPrimitive?.contentOrNull.orEmpty()
                        val spId = uri.substringAfterLast(':', "")
                        val artists = data["artists"]?.jsonObject?.get("items")?.jsonArray.orEmpty()
                            .mapNotNull { a -> a.jsonObject["profile"]?.jsonObject?.get("name")?.jsonPrimitive?.contentOrNull }
                            .take(3)
                            .joinToString(", ")
                            .ifBlank { "Spotify" }
                        val album = data["albumOfTrack"]?.jsonObject?.get("name")?.jsonPrimitive?.contentOrNull
                            ?.takeIf { s -> s.isNotBlank() } ?: playlistTitle
                        val sources = data["albumOfTrack"]?.jsonObject?.get("coverArt")?.jsonObject
                            ?.get("sources")?.jsonArray.orEmpty()
                        val cov = sources.firstOrNull { s -> s.jsonObject["width"]?.jsonPrimitive?.longOrNull == 300L }
                            ?.jsonObject?.get("url")?.jsonPrimitive?.contentOrNull
                            ?: sources.firstOrNull()?.jsonObject?.get("url")?.jsonPrimitive?.contentOrNull
                            ?: fallbackCover
                        val dur = data["trackDuration"]?.jsonObject?.get("totalMilliseconds")?.jsonPrimitive?.longOrNull ?: 0L
                        val tid = if (spId.isNotBlank()) "sp:$spId" else "sp:${(artists + name).hashCode()}"
                        parsed.add(
                            TrackItem(
                                id = tid,
                                title = name,
                                artist = artists,
                                album = album,
                                durationMs = dur,
                                coverUrl = cov,
                            )
                        )
                    }
                    total to parsed
                }
            } catch (_: Throwable) {
                null
            }
        }

        val first = fetchPage(0) ?: return@coroutineScope emptyList()
        val total = first.first
        val pages = mutableListOf(0 to first.second)
        onProgress(first.second.size, total.coerceAtLeast(first.second.size), playlistTitle)

        if (total > 300) {
            val offsets = (300 until total step 300).toList()
            val extra = offsets.map { off ->
                async(Dispatchers.IO) {
                    val p = fetchPage(off)
                    off to (p?.second ?: emptyList())
                }
            }.awaitAll()
            pages.addAll(extra)
        }
        pages.sortedBy { it.first }
            .flatMap { it.second }
            .distinctBy { it.id }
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
        if (!isAllowedHost(url, youtubeHosts)) return null
        val listId = url.toHttpUrlOrNull()?.queryParameter("list") ?: return null
        return if (Regex("^[A-Za-z0-9_-]{10,}$").matches(listId)) listId else null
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
