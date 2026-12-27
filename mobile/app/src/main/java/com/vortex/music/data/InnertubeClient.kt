package com.vortex.music.data

import com.vortex.music.model.AlbumPage
import com.vortex.music.model.ArtistPage
import com.vortex.music.model.LyricLine
import com.vortex.music.model.SearchBundle
import com.vortex.music.model.SearchEntity
import com.vortex.music.model.SearchEntityKind
import com.vortex.music.model.TrackItem
import com.vortex.music.model.TrackSource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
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
import java.net.URLEncoder
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit

data class ResolvedStream(
    val url: String,
    val durationMs: Long?,
    val userAgent: String,
)

class InnertubeClient {
    private val json = Json { ignoreUnknownKeys = true }
    private val jsonMedia = "application/json; charset=utf-8".toMediaType()

    private val http = OkHttpClient.Builder()
        .connectTimeout(12, TimeUnit.SECONDS)
        .readTimeout(18, TimeUnit.SECONDS)
        .followRedirects(true)
        .build()

    private data class CachedStream(val stream: ResolvedStream, val expiresAt: Long)
    private val streamCache = ConcurrentHashMap<String, CachedStream>()
    private val lyricsCache = ConcurrentHashMap<String, List<LyricLine>>()
    @Volatile
    private var cachedVisitorData: String? = null
    @Volatile
    private var visitorFetchedAt: Long = 0L

    private val webRemixUa =
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    private val visionOsUa =
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
    private val iosUa =
        "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)"

    fun clearCache() {
        streamCache.clear()
        lyricsCache.clear()
    }

    private fun webRemixContext(): JsonObject = buildJsonObject {
        putJsonObject("client") {
            put("clientName", "WEB_REMIX")
            put("clientVersion", "1.20250219.01.00")
            put("hl", "es")
            put("gl", "ES")
        }
    }

    private fun postMusicJson(endpoint: String, body: JsonObject): JsonObject? {
        val req = Request.Builder()
            .url("https://music.youtube.com/youtubei/v1/$endpoint?prettyPrint=false")
            .header("User-Agent", webRemixUa)
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20250219.01.00")
            .header("Accept-Language", "es-ES,es;q=0.9,en;q=0.8")
            .post(body.toString().toRequestBody(jsonMedia))
            .build()
        return try {
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return null
                val raw = resp.body?.string() ?: return null
                json.parseToJsonElement(raw).jsonObject
            }
        } catch (_: Throwable) {
            null
        }
    }

    suspend fun search(query: String): SearchBundle = withContext(Dispatchers.IO) {
        val q = query.trim()
        if (q.isEmpty()) return@withContext SearchBundle()

        // Run general search + song-filtered search for crisp Nuvo-grade coverage!
        val bodyAll = buildJsonObject {
            put("context", webRemixContext())
            put("query", q)
        }
        val bodySongs = buildJsonObject {
            put("context", webRemixContext())
            put("query", q)
            put("params", "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D") // YT Music Songs filter
        }

        val (rootAll, rootSongs) = coroutineScope {
            val dAll = async { postMusicJson("search", bodyAll) }
            val dSongs = async { postMusicJson("search", bodySongs) }
            dAll.await() to dSongs.await()
        }

        val songs = LinkedHashMap<String, TrackItem>()
        val artists = LinkedHashMap<String, SearchEntity>()
        val albums = LinkedHashMap<String, SearchEntity>()
        val playlists = LinkedHashMap<String, SearchEntity>()
        var topEntity: SearchEntity? = null

        fun ingestCard(obj: JsonObject) {
            val title = textOf(obj["title"])
            val subRuns = runsOf(obj["subtitle"])
            val cover = bestThumb(obj["thumbnail"])
            val nav = obj["onTap"]?.jsonObject ?: obj["title"]?.jsonObject?.get("runs")
                ?.jsonArray?.firstOrNull()?.jsonObject?.get("navigationEndpoint")?.jsonObject
            val browse = nav?.get("browseEndpoint")?.jsonObject
            val browseId = browse?.get("browseId")?.jsonPrimitive?.contentOrNull
            val videoId = nav?.get("watchEndpoint")?.jsonObject?.get("videoId")?.jsonPrimitive?.contentOrNull

            if (!browseId.isNullOrBlank() && title.isNotBlank()) {
                val kind = when {
                    browseId.startsWith("UC") -> SearchEntityKind.Artist
                    browseId.startsWith("MPRE") || browseId.startsWith("OLAK") -> SearchEntityKind.Album
                    else -> SearchEntityKind.Playlist
                }
                val ent = SearchEntity(
                    id = browseId,
                    title = title,
                    subtitle = subRuns.joinToString("").ifBlank {
                        when (kind) {
                            SearchEntityKind.Artist -> "Artista"
                            SearchEntityKind.Album -> "Álbum"
                            SearchEntityKind.Playlist -> "Playlist"
                        }
                    },
                    kind = kind,
                    coverUrl = cover,
                )
                if (topEntity == null) topEntity = ent
                when (kind) {
                    SearchEntityKind.Artist -> artists.putIfAbsent(browseId, ent)
                    SearchEntityKind.Album -> albums.putIfAbsent(browseId, ent)
                    SearchEntityKind.Playlist -> playlists.putIfAbsent(browseId, ent)
                }
            } else if (!videoId.isNullOrBlank() && title.isNotBlank()) {
                val (artist, album, durMs, artistId) = parseSubtitleMeta(subRuns, obj["subtitle"])
                songs.putIfAbsent(
                    videoId,
                    TrackItem(
                        id = videoId,
                        title = title,
                        artist = artist,
                        album = album,
                        durationMs = durMs,
                        source = TrackSource.YouTube,
                        coverUrl = cover ?: "https://i.ytimg.com/vi/$videoId/hqdefault.jpg",
                        artistId = artistId,
                    )
                )
            }
        }

        fun ingestListItem(obj: JsonObject) {
            val cols = obj["flexColumns"]?.jsonArray ?: return
            val titleCol = cols.getOrNull(0)?.jsonObject
                ?.get("musicResponsiveListItemFlexColumnRenderer")?.jsonObject
                ?.get("text")
            val subCol = cols.getOrNull(1)?.jsonObject
                ?.get("musicResponsiveListItemFlexColumnRenderer")?.jsonObject
                ?.get("text")

            val title = textOf(titleCol)
            if (title.isBlank()) return
            val cover = bestThumb(obj["thumbnail"])

            val videoId = obj["playlistItemData"]?.jsonObject?.get("videoId")?.jsonPrimitive?.contentOrNull
                ?: titleCol?.jsonObject?.get("runs")?.jsonArray?.firstOrNull()?.jsonObject
                    ?.get("navigationEndpoint")?.jsonObject?.get("watchEndpoint")?.jsonObject
                    ?.get("videoId")?.jsonPrimitive?.contentOrNull
                ?: obj["overlay"]?.jsonObject?.get("musicItemThumbnailOverlayRenderer")?.jsonObject
                    ?.get("content")?.jsonObject?.get("musicPlayButtonRenderer")?.jsonObject
                    ?.get("playNavigationEndpoint")?.jsonObject?.get("watchEndpoint")?.jsonObject
                    ?.get("videoId")?.jsonPrimitive?.contentOrNull

            if (!videoId.isNullOrBlank()) {
                val subRuns = runsOf(subCol)
                val (artist, album, durMs, artistId) = parseSubtitleMeta(subRuns, subCol)
                songs.putIfAbsent(
                    videoId,
                    TrackItem(
                        id = videoId,
                        title = title,
                        artist = artist,
                        album = album,
                        durationMs = durMs,
                        source = TrackSource.YouTube,
                        coverUrl = cover ?: "https://i.ytimg.com/vi/$videoId/hqdefault.jpg",
                        artistId = artistId,
                    )
                )
                return
            }

            val browseId = obj["navigationEndpoint"]?.jsonObject?.get("browseEndpoint")?.jsonObject
                ?.get("browseId")?.jsonPrimitive?.contentOrNull
            if (!browseId.isNullOrBlank()) {
                val kind = when {
                    browseId.startsWith("UC") -> SearchEntityKind.Artist
                    browseId.startsWith("MPRE") || browseId.startsWith("OLAK") -> SearchEntityKind.Album
                    else -> SearchEntityKind.Playlist
                }
                val ent = SearchEntity(
                    id = browseId,
                    title = title,
                    subtitle = textOf(subCol),
                    kind = kind,
                    coverUrl = cover,
                )
                when (kind) {
                    SearchEntityKind.Artist -> artists.putIfAbsent(browseId, ent)
                    SearchEntityKind.Album -> albums.putIfAbsent(browseId, ent)
                    SearchEntityKind.Playlist -> playlists.putIfAbsent(browseId, ent)
                }
            }
        }

        fun walk(el: JsonElement?) {
            when (el) {
                is JsonObject -> {
                    el["musicCardShelfRenderer"]?.jsonObject?.let { ingestCard(it) }
                    el["musicResponsiveListItemRenderer"]?.jsonObject?.let { ingestListItem(it) }
                    for (v in el.values) walk(v)
                }
                is JsonArray -> {
                    for (item in el) walk(item)
                }
                else -> Unit
            }
        }

        walk(rootSongs)
        walk(rootAll)

        SearchBundle(
            topEntity = topEntity ?: artists.values.firstOrNull(),
            songs = songs.values.toList(),
            artists = artists.values.take(10),
            albums = albums.values.take(10),
            playlists = playlists.values.take(8),
        )
    }

    suspend fun fetchDiscoverTracks(): List<TrackItem> = withContext(Dispatchers.IO) {
        val seeds = listOf("top hits 2025", "jpop hits", "electronic chill")
        val bundle = search(seeds.first())
        bundle.songs.take(16)
    }

    suspend fun fetchArtistPage(artistId: String?, fallbackName: String, fallbackCover: String?): ArtistPage =
        withContext(Dispatchers.IO) {
            val bid = if (!artistId.isNullOrBlank() && artistId.startsWith("UC")) {
                artistId
            } else {
                search(fallbackName).artists.firstOrNull()?.id
            }

            if (bid.isNullOrBlank()) {
                val res = search(fallbackName)
                return@withContext ArtistPage(
                    id = "",
                    name = fallbackName,
                    coverUrl = fallbackCover ?: res.songs.firstOrNull()?.bestCoverUrl(),
                    bannerUrl = fallbackCover ?: res.songs.firstOrNull()?.bestCoverUrl(),
                    tracks = res.songs,
                    albums = res.albums,
                )
            }

            val body = buildJsonObject {
                put("context", webRemixContext())
                put("browseId", bid)
            }
            val root = postMusicJson("browse", body) ?: return@withContext ArtistPage(
                id = bid,
                name = fallbackName,
                coverUrl = fallbackCover,
            )

            val header = root["header"]?.jsonObject?.get("musicImmersiveHeaderRenderer")?.jsonObject
                ?: root["header"]?.jsonObject?.get("musicVisualHeaderRenderer")?.jsonObject
            val name = textOf(header?.get("title")).ifBlank { fallbackName }
            val desc = textOf(header?.get("description"))
            val listeners = textOf(header?.get("monthlyListenerCount"))
            val banner = bestThumb(header?.get("thumbnail")) ?: fallbackCover

            val tracks = LinkedHashMap<String, TrackItem>()
            val albums = LinkedHashMap<String, SearchEntity>()

            fun walk(el: JsonElement?) {
                when (el) {
                    is JsonObject -> {
                        el["musicResponsiveListItemRenderer"]?.jsonObject?.let { item ->
                            val cols = item["flexColumns"]?.jsonArray
                            val title = textOf(
                                cols?.getOrNull(0)?.jsonObject
                                    ?.get("musicResponsiveListItemFlexColumnRenderer")?.jsonObject
                                    ?.get("text")
                            )
                            val subCol = cols?.getOrNull(1)?.jsonObject
                                ?.get("musicResponsiveListItemFlexColumnRenderer")?.jsonObject
                                ?.get("text")
                            val vid = item["playlistItemData"]?.jsonObject?.get("videoId")?.jsonPrimitive?.contentOrNull
                                ?: item["overlay"]?.jsonObject?.get("musicItemThumbnailOverlayRenderer")?.jsonObject
                                    ?.get("content")?.jsonObject?.get("musicPlayButtonRenderer")?.jsonObject
                                    ?.get("playNavigationEndpoint")?.jsonObject?.get("watchEndpoint")?.jsonObject
                                    ?.get("videoId")?.jsonPrimitive?.contentOrNull
                            if (!vid.isNullOrBlank() && title.isNotBlank()) {
                                val (_, album, durMs, _) = parseSubtitleMeta(runsOf(subCol), subCol)
                                tracks.putIfAbsent(
                                    vid,
                                    TrackItem(
                                        id = vid,
                                        title = title,
                                        artist = name,
                                        album = album,
                                        durationMs = durMs,
                                        source = TrackSource.YouTube,
                                        coverUrl = bestThumb(item["thumbnail"])
                                            ?: "https://i.ytimg.com/vi/$vid/hqdefault.jpg",
                                        artistId = bid,
                                    )
                                )
                            }
                        }
                        el["musicTwoRowItemRenderer"]?.jsonObject?.let { card ->
                            val relTitle = textOf(card["title"])
                            val relId = card["navigationEndpoint"]?.jsonObject
                                ?.get("browseEndpoint")?.jsonObject
                                ?.get("browseId")?.jsonPrimitive?.contentOrNull
                            if (!relId.isNullOrBlank() && relTitle.isNotBlank() &&
                                (relId.startsWith("MPRE") || relId.startsWith("OLAK"))
                            ) {
                                albums.putIfAbsent(
                                    relId,
                                    SearchEntity(
                                        id = relId,
                                        title = relTitle,
                                        subtitle = textOf(card["subtitle"]),
                                        kind = SearchEntityKind.Album,
                                        coverUrl = bestThumb(card["thumbnailRenderer"]),
                                    )
                                )
                            }
                        }
                        for (v in el.values) walk(v)
                    }
                    is JsonArray -> for (i in el) walk(i)
                    else -> Unit
                }
            }
            walk(root)

            // If artist page had few tracks, enrich with song search for the artist
            if (tracks.size < 8) {
                val extra = search(name).songs
                for (t in extra) {
                    if (t.artist.contains(name, ignoreCase = true)) {
                        tracks.putIfAbsent(t.id, t)
                    }
                }
            }

            ArtistPage(
                id = bid,
                name = name,
                description = desc,
                monthlyListeners = listeners,
                coverUrl = fallbackCover ?: banner,
                bannerUrl = banner,
                tracks = tracks.values.toList(),
                albums = albums.values.toList(),
            )
        }

    suspend fun fetchAlbumOrPlaylist(browseId: String, fallbackTitle: String, fallbackCover: String?): AlbumPage =
        withContext(Dispatchers.IO) {
            val body = buildJsonObject {
                put("context", webRemixContext())
                put("browseId", browseId)
            }
            val root = postMusicJson("browse", body) ?: return@withContext AlbumPage(
                id = browseId,
                title = fallbackTitle,
                coverUrl = fallbackCover,
            )

            var headerTitle = fallbackTitle
            var headerSub = ""
            var headerCover = fallbackCover
            val tracks = LinkedHashMap<String, TrackItem>()

            fun walk(el: JsonElement?) {
                when (el) {
                    is JsonObject -> {
                        el["musicResponsiveHeaderRenderer"]?.jsonObject?.let { h ->
                            val t = textOf(h["title"])
                            if (t.isNotBlank()) headerTitle = t
                            val s = textOf(h["straplineTextOne"]).ifBlank { textOf(h["subtitle"]) }
                            if (s.isNotBlank()) headerSub = s
                            bestThumb(h["thumbnail"])?.let { headerCover = it }
                        }
                        el["musicDetailHeaderRenderer"]?.jsonObject?.let { h ->
                            val t = textOf(h["title"])
                            if (t.isNotBlank()) headerTitle = t
                            val s = textOf(h["subtitle"])
                            if (s.isNotBlank()) headerSub = s
                            bestThumb(h["thumbnail"])?.let { headerCover = it }
                        }
                        el["musicResponsiveListItemRenderer"]?.jsonObject?.let { item ->
                            val cols = item["flexColumns"]?.jsonArray
                            val title = textOf(
                                cols?.getOrNull(0)?.jsonObject
                                    ?.get("musicResponsiveListItemFlexColumnRenderer")?.jsonObject
                                    ?.get("text")
                            )
                            val subCol = cols?.getOrNull(1)?.jsonObject
                                ?.get("musicResponsiveListItemFlexColumnRenderer")?.jsonObject
                                ?.get("text")
                            val fixedCol = item["fixedColumns"]?.jsonArray?.firstOrNull()?.jsonObject
                                ?.get("musicResponsiveListItemFixedColumnRenderer")?.jsonObject
                                ?.get("text")
                            val vid = item["playlistItemData"]?.jsonObject?.get("videoId")?.jsonPrimitive?.contentOrNull
                                ?: item["overlay"]?.jsonObject?.get("musicItemThumbnailOverlayRenderer")?.jsonObject
                                    ?.get("content")?.jsonObject?.get("musicPlayButtonRenderer")?.jsonObject
                                    ?.get("playNavigationEndpoint")?.jsonObject?.get("watchEndpoint")?.jsonObject
                                    ?.get("videoId")?.jsonPrimitive?.contentOrNull
                            if (!vid.isNullOrBlank() && title.isNotBlank()) {
                                val (artist, _, dur1, artistId) = parseSubtitleMeta(runsOf(subCol), subCol)
                                val dur2 = parseDurationMs(textOf(fixedCol))
                                tracks.putIfAbsent(
                                    vid,
                                    TrackItem(
                                        id = vid,
                                        title = title,
                                        artist = if (artist == "Artista desconocido" && headerSub.isNotBlank()) headerSub else artist,
                                        album = headerTitle,
                                        durationMs = if (dur2 > 0) dur2 else dur1,
                                        source = TrackSource.YouTube,
                                        coverUrl = bestThumb(item["thumbnail"]) ?: headerCover
                                            ?: "https://i.ytimg.com/vi/$vid/hqdefault.jpg",
                                        artistId = artistId,
                                    )
                                )
                            }
                        }
                        for (v in el.values) walk(v)
                    }
                    is JsonArray -> for (i in el) walk(i)
                    else -> Unit
                }
            }
            walk(root)

            AlbumPage(
                id = browseId,
                title = headerTitle,
                subtitle = headerSub,
                coverUrl = headerCover,
                tracks = tracks.values.toList(),
            )
        }

    private fun getVisitorData(): String? {
        val now = System.currentTimeMillis()
        cachedVisitorData?.let { v ->
            if (now - visitorFetchedAt < 6L * 3600L * 1000L) return v
        }
        val body = buildJsonObject {
            putJsonObject("context") {
                putJsonObject("client") {
                    put("clientName", "WEB")
                    put("clientVersion", "2.20250219.01.00")
                    put("hl", "en")
                }
            }
        }
        val req = Request.Builder()
            .url("https://www.youtube.com/youtubei/v1/visitor_id?prettyPrint=false")
            .header("User-Agent", visionOsUa)
            .post(body.toString().toRequestBody(jsonMedia))
            .build()
        return try {
            http.newCall(req).execute().use { resp ->
                val raw = resp.body?.string() ?: return null
                val root = json.parseToJsonElement(raw).jsonObject
                val v = root["responseContext"]?.jsonObject?.get("visitorData")?.jsonPrimitive?.contentOrNull
                if (!v.isNullOrBlank()) {
                    cachedVisitorData = v
                    visitorFetchedAt = now
                }
                v
            }
        } catch (_: Throwable) {
            cachedVisitorData
        }
    }

    /**
     * Multi-strategy direct audio stream resolver (VISIONOS 1.02 + visitorData -> IOS 20.10.4 -> Piped API).
     * Verified live against YouTube returning HTTP 206 across start, middle & end of full M4A/AAC streams!
     */
    suspend fun resolveAudioStream(videoId: String): ResolvedStream? = withContext(Dispatchers.IO) {
        val now = System.currentTimeMillis()
        streamCache[videoId]?.let { cached ->
            if (cached.expiresAt > now) return@withContext cached.stream
        }

        val visitor = getVisitorData()
        val resolved =
            tryInnertubePlayer(
                videoId = videoId,
                clientName = "VISIONOS",
                clientVersion = "1.02",
                clientIdHeader = "101",
                userAgent = visionOsUa,
                visitorData = visitor,
                includeHtml5Pref = true,
                extraClientFields = mapOf(
                    "deviceMake" to "Apple",
                    "deviceModel" to "RealityDevice17,1",
                    "userAgent" to visionOsUa,
                    "osName" to "visionOS",
                    "osVersion" to "26.5.23O471",
                    "timeZone" to "UTC",
                ),
            )
                ?: tryInnertubePlayer(
                    videoId = videoId,
                    clientName = "IOS",
                    clientVersion = "20.10.4",
                    clientIdHeader = "5",
                    userAgent = iosUa,
                    visitorData = visitor,
                    includeHtml5Pref = false,
                    extraClientFields = mapOf(
                        "deviceMake" to "Apple",
                        "deviceModel" to "iPhone16,2",
                        "osName" to "iPhone",
                        "osVersion" to "18.3.2.22D82",
                    ),
                )
                ?: tryPipedFallback(videoId)

        if (resolved != null) {
            streamCache[videoId] = CachedStream(resolved, now + 90L * 60L * 1000L)
        }
        resolved
    }

    private fun tryInnertubePlayer(
        videoId: String,
        clientName: String,
        clientVersion: String,
        clientIdHeader: String,
        userAgent: String,
        visitorData: String?,
        includeHtml5Pref: Boolean,
        extraClientFields: Map<String, String>,
    ): ResolvedStream? {
        val body = buildJsonObject {
            put("videoId", videoId)
            put("contentCheckOk", true)
            put("racyCheckOk", true)
            if (includeHtml5Pref) {
                putJsonObject("playbackContext") {
                    putJsonObject("contentPlaybackContext") {
                        put("html5Preference", "HTML5_PREF_WANTS")
                    }
                }
            }
            putJsonObject("context") {
                putJsonObject("client") {
                    put("clientName", clientName)
                    put("clientVersion", clientVersion)
                    put("hl", "en")
                    put("utcOffsetMinutes", 0)
                    if (!visitorData.isNullOrBlank()) put("visitorData", visitorData)
                    for ((k, v) in extraClientFields) {
                        put(k, v)
                    }
                }
            }
        }

        val reqBuilder = Request.Builder()
            .url("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", userAgent)
            .header("Origin", "https://www.youtube.com")
            .header("X-YouTube-Client-Name", clientIdHeader)
            .header("X-YouTube-Client-Version", clientVersion)
        if (!visitorData.isNullOrBlank()) {
            reqBuilder.header("X-Goog-Visitor-Id", visitorData)
        }
        val req = reqBuilder
            .post(body.toString().toRequestBody(jsonMedia))
            .build()

        return try {
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return null
                val raw = resp.body?.string() ?: return null
                val root = json.parseToJsonElement(raw).jsonObject
                val sd = root["streamingData"]?.jsonObject ?: return null

                val durSec = root["videoDetails"]?.jsonObject?.get("lengthSeconds")
                    ?.jsonPrimitive?.contentOrNull?.toLongOrNull()
                val durMs = durSec?.times(1000L)

                val adaptive = sd["adaptiveFormats"]?.jsonArray.orEmpty()
                val candidates = adaptive.mapNotNull { el ->
                    val o = el.jsonObject
                    val mime = o["mimeType"]?.jsonPrimitive?.contentOrNull.orEmpty()
                    val url = o["url"]?.jsonPrimitive?.contentOrNull
                    if (url.isNullOrBlank() || !mime.startsWith("audio/")) return@mapNotNull null
                    val bitrate = o["bitrate"]?.jsonPrimitive?.intOrNull ?: 0
                    val approxDur = o["approxDurationMs"]?.jsonPrimitive?.contentOrNull?.toLongOrNull()
                    // Strongly prefer M4A/AAC-LC (itag 140, verified HTTP 206 start-to-end on VISIONOS)
                    // over Opus/other formats for maximum hardware compatibility across all Android phones
                    val bonus = when {
                        mime.contains("mp4a.40.2") -> 250_000
                        mime.contains("mp4a") -> 180_000
                        mime.contains("opus") -> 20_000
                        else -> 0
                    }
                    Triple(url, bitrate + bonus, approxDur)
                }.sortedByDescending { it.second }

                candidates.firstOrNull()?.let { (url, _, approxDur) ->
                    return ResolvedStream(url = url, durationMs = durMs ?: approxDur, userAgent = userAgent)
                }

                val hls = sd["hlsManifestUrl"]?.jsonPrimitive?.contentOrNull
                if (!hls.isNullOrBlank()) {
                    return ResolvedStream(url = hls, durationMs = durMs, userAgent = userAgent)
                }
                null
            }
        } catch (_: Throwable) {
            null
        }
    }

    private fun tryPipedFallback(videoId: String): ResolvedStream? {
        val hosts = listOf(
            "https://pipedapi.kavin.rocks",
            "https://pipedapi.adminforge.de",
            "https://api.piped.private.coffee",
        )
        for (host in hosts) {
            try {
                val req = Request.Builder()
                    .url("$host/streams/$videoId")
                    .header("User-Agent", webRemixUa)
                    .get()
                    .build()
                http.newCall(req).execute().use { resp ->
                    if (!resp.isSuccessful) return@use
                    val raw = resp.body?.string() ?: return@use
                    val root = json.parseToJsonElement(raw).jsonObject
                    val dur = root["duration"]?.jsonPrimitive?.longOrNull?.times(1000L)
                    val streams = root["audioStreams"]?.jsonArray.orEmpty()
                    val best = streams.mapNotNull { el ->
                        val o = el.jsonObject
                        val url = o["url"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null
                        val br = o["bitrate"]?.jsonPrimitive?.intOrNull ?: 0
                        url to br
                    }.maxByOrNull { it.second }
                    if (best != null) {
                        return ResolvedStream(url = best.first, durationMs = dur, userAgent = webRemixUa)
                    }
                }
            } catch (_: Throwable) {
                continue
            }
        }
        return null
    }

    /**
     * Fetch synced lyrics from LRCLIB (same clean LRC format as Vortex Desktop!).
     */
    suspend fun fetchLyrics(track: TrackItem): List<LyricLine> = withContext(Dispatchers.IO) {
        lyricsCache[track.id]?.let { return@withContext it }

        val cleanTitle = track.title
            .replace(Regex("\\s*[(\\[](Official|Video|Audio|Lyrics|HD|4K|MV).*?[)\\]]", RegexOption.IGNORE_CASE), "")
            .trim()
        val qTrack = URLEncoder.encode(cleanTitle.ifBlank { track.title }, "UTF-8")
        val qArtist = URLEncoder.encode(track.artist, "UTF-8")

        val urls = listOf(
            "https://lrclib.net/api/get?track_name=$qTrack&artist_name=$qArtist",
            "https://lrclib.net/api/search?q=${URLEncoder.encode("${track.artist} $cleanTitle", "UTF-8")}",
        )

        for (u in urls) {
            try {
                val req = Request.Builder()
                    .url(u)
                    .header("User-Agent", "VortexMobile/1.0.0")
                    .get()
                    .build()
                http.newCall(req).execute().use { resp ->
                    if (!resp.isSuccessful) return@use
                    val raw = resp.body?.string() ?: return@use
                    val el = json.parseToJsonElement(raw)
                    val obj = when (el) {
                        is JsonObject -> el
                        is JsonArray -> el.firstOrNull()?.jsonObject
                        else -> null
                    } ?: return@use

                    val synced = obj["syncedLyrics"]?.jsonPrimitive?.contentOrNull
                    if (!synced.isNullOrBlank()) {
                        val parsed = parseLrc(synced)
                        if (parsed.isNotEmpty()) {
                            lyricsCache[track.id] = parsed
                            return@withContext parsed
                        }
                    }
                    val plain = obj["plainLyrics"]?.jsonPrimitive?.contentOrNull
                    if (!plain.isNullOrBlank()) {
                        val lines = plain.lines().map { it.trim() }.filter { it.isNotEmpty() }
                            .map { LyricLine(timeMs = -1L, text = it) }
                        if (lines.isNotEmpty()) {
                            lyricsCache[track.id] = lines
                            return@withContext lines
                        }
                    }
                }
            } catch (_: Throwable) {
                continue
            }
        }
        emptyList()
    }

    private fun parseLrc(lrc: String): List<LyricLine> {
        val regex = Regex("\\[(\\d{1,2}):(\\d{2})(?:\\.(\\d{1,3}))?]\\s*(.*)")
        val out = mutableListOf<LyricLine>()
        for (line in lrc.lines()) {
            val m = regex.matchEntire(line.trim()) ?: continue
            val min = m.groupValues[1].toLongOrNull() ?: continue
            val sec = m.groupValues[2].toLongOrNull() ?: continue
            val fracStr = m.groupValues[3]
            val ms = when (fracStr.length) {
                0 -> 0L
                1 -> (fracStr.toLongOrNull() ?: 0L) * 100L
                2 -> (fracStr.toLongOrNull() ?: 0L) * 10L
                else -> fracStr.take(3).toLongOrNull() ?: 0L
            }
            val text = m.groupValues[4].trim()
            if (text.isNotEmpty()) {
                out.add(LyricLine(timeMs = min * 60_000L + sec * 1_000L + ms, text = text))
            }
        }
        return out.sortedBy { it.timeMs }
    }

    // ---- JSON helpers ----

    private fun textOf(el: JsonElement?): String {
        val o = el as? JsonObject ?: return ""
        o["simpleText"]?.jsonPrimitive?.contentOrNull?.let { return it }
        val runs = o["runs"] as? JsonArray ?: return ""
        return runs.mapNotNull { it.jsonObject["text"]?.jsonPrimitive?.contentOrNull }.joinToString("")
    }

    private fun runsOf(el: JsonElement?): List<String> {
        val o = el as? JsonObject ?: return emptyList()
        val runs = o["runs"] as? JsonArray ?: return emptyList()
        return runs.mapNotNull { it.jsonObject["text"]?.jsonPrimitive?.contentOrNull }
    }

    private fun bestThumb(el: JsonElement?): String? {
        val o = el as? JsonObject ?: return null
        val thumbs = o["musicThumbnailRenderer"]?.jsonObject?.get("thumbnail")?.jsonObject
            ?.get("thumbnails")?.jsonArray
            ?: o["thumbnails"]?.jsonArray
            ?: return null
        val url = thumbs.lastOrNull()?.jsonObject?.get("url")?.jsonPrimitive?.contentOrNull ?: return null
        return url.replace(Regex("=w\\d+-h\\d+"), "=w544-h544")
    }

    private data class SubMeta(val artist: String, val album: String, val durationMs: Long, val artistId: String?)

    private fun parseSubtitleMeta(runs: List<String>, rawSub: JsonElement?): SubMeta {
        val parts = runs.map { it.trim() }.filter { it.isNotEmpty() && it != "•" && it != "·" }
        var durMs = 0L
        var artistId: String? = null

        (rawSub as? JsonObject)?.get("runs")?.let { it as? JsonArray }?.forEach { r ->
            val bid = r.jsonObject["navigationEndpoint"]?.jsonObject
                ?.get("browseEndpoint")?.jsonObject
                ?.get("browseId")?.jsonPrimitive?.contentOrNull
            if (bid != null && bid.startsWith("UC") && artistId == null) {
                artistId = bid
            }
        }

        val cleaned = mutableListOf<String>()
        for (p in parts) {
            val d = parseDurationMs(p)
            if (d > 0L) {
                durMs = d
                continue
            }
            if (p.equals("Canción", true) || p.equals("Song", true) ||
                p.equals("Vídeo", true) || p.equals("Video", true) ||
                p.contains("reproducciones", true) || p.contains("plays", true) ||
                p.contains("views", true)
            ) {
                continue
            }
            cleaned.add(p)
        }

        val artist = cleaned.getOrNull(0) ?: "Artista desconocido"
        val album = cleaned.getOrNull(1) ?: ""
        return SubMeta(artist, album, durMs, artistId)
    }

    private fun parseDurationMs(s: String): Long {
        val t = s.trim()
        if (!t.contains(':')) return 0L
        val segs = t.split(':')
        if (segs.size !in 2..3) return 0L
        val nums = segs.map { it.toLongOrNull() ?: return 0L }
        val totalSec = if (nums.size == 2) nums[0] * 60 + nums[1] else nums[0] * 3600 + nums[1] * 60 + nums[2]
        return totalSec * 1000L
    }

    fun extractYouTubeVideoId(input: String): String? {
        val trimmed = input.trim()
        val patterns = listOf(
            Regex("(?:youtube\\.com/watch\\?v=|music\\.youtube\\.com/watch\\?v=|youtu\\.be/|youtube\\.com/shorts/)([A-Za-z0-9_-]{11})"),
        )
        for (re in patterns) {
            re.find(trimmed)?.groupValues?.getOrNull(1)?.let { return it }
        }
        return null
    }
}
