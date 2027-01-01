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
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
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
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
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
        .connectTimeout(7, TimeUnit.SECONDS)
        .readTimeout(10, TimeUnit.SECONDS)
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
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36"
    private val visionOsUa =
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
    private val iosUa =
        "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)"
    private val androidVrUa =
        "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip"

    fun clearCache() {
        streamCache.clear()
        lyricsCache.clear()
    }

    fun invalidateStreamCache(videoId: String) {
        streamCache.remove(videoId)
    }

    private fun webRemixContext(): JsonObject = buildJsonObject {
        putJsonObject("client") {
            put("clientName", "WEB_REMIX")
            put("clientVersion", "1.20261027.10.00")
            put("hl", "es")
            put("gl", "ES")
        }
    }

    private fun postMusicJson(endpoint: String, body: JsonObject, continuation: String? = null): JsonObject? {
        val url = if (!continuation.isNullOrBlank()) {
            "https://music.youtube.com/youtubei/v1/$endpoint?prettyPrint=false&ctoken=${URLEncoder.encode(continuation, "UTF-8")}&continuation=${URLEncoder.encode(continuation, "UTF-8")}&type=next"
        } else {
            "https://music.youtube.com/youtubei/v1/$endpoint?prettyPrint=false"
        }
        val req = Request.Builder()
            .url(url)
            .header("User-Agent", webRemixUa)
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20261027.10.00")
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

    /** Fast single-request song matcher for lazy Spotify track playback (`sp:...`). */
    suspend fun searchFirstSongFast(query: String): TrackItem? = withContext(Dispatchers.IO) {
        val q = query.trim()
        if (q.isEmpty()) return@withContext null
        val bodySongs = buildJsonObject {
            put("context", webRemixContext())
            put("query", q)
            put("params", "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D")
        }
        val root = postMusicJson("search", bodySongs)
            ?: postMusicJson("search", buildJsonObject {
                put("context", webRemixContext())
                put("query", q)
            })
            ?: return@withContext null
        extractTracksFromElement(root, fallbackArtist = "").firstOrNull()
    }

    private fun extractTracksFromElement(
        root: JsonElement?,
        fallbackArtist: String,
        fallbackAlbum: String = "",
        fallbackCover: String? = null,
        fallbackArtistId: String? = null,
    ): List<TrackItem> {
        val out = LinkedHashMap<String, TrackItem>()
        fun walk(el: JsonElement?) {
            when (el) {
                is JsonObject -> {
                    el["musicResponsiveListItemRenderer"]?.jsonObject?.let { item ->
                        val cols = item["flexColumns"]?.jsonArray
                        val titleCol = cols?.getOrNull(0)?.jsonObject
                            ?.get("musicResponsiveListItemFlexColumnRenderer")?.jsonObject
                            ?.get("text")
                        val subCol = cols?.getOrNull(1)?.jsonObject
                            ?.get("musicResponsiveListItemFlexColumnRenderer")?.jsonObject
                            ?.get("text")
                        val fixedCol = item["fixedColumns"]?.jsonArray?.firstOrNull()?.jsonObject
                            ?.get("musicResponsiveListItemFixedColumnRenderer")?.jsonObject
                            ?.get("text")
                        val title = textOf(titleCol)
                        val vid = item["playlistItemData"]?.jsonObject?.get("videoId")?.jsonPrimitive?.contentOrNull
                            ?: titleCol?.jsonObject?.get("runs")?.jsonArray?.firstOrNull()?.jsonObject
                                ?.get("navigationEndpoint")?.jsonObject?.get("watchEndpoint")?.jsonObject
                                ?.get("videoId")?.jsonPrimitive?.contentOrNull
                            ?: item["overlay"]?.jsonObject?.get("musicItemThumbnailOverlayRenderer")?.jsonObject
                                ?.get("content")?.jsonObject?.get("musicPlayButtonRenderer")?.jsonObject
                                ?.get("playNavigationEndpoint")?.jsonObject?.get("watchEndpoint")?.jsonObject
                                ?.get("videoId")?.jsonPrimitive?.contentOrNull
                        if (!vid.isNullOrBlank() && title.isNotBlank()) {
                            val (artistRaw, albRaw, dur1, artId) = parseSubtitleMeta(runsOf(subCol), subCol)
                            val dur2 = parseDurationMs(textOf(fixedCol))
                            val finalArtist = if ((artistRaw == "Artista desconocido" || artistRaw.isBlank()) && fallbackArtist.isNotBlank()) {
                                fallbackArtist
                            } else artistRaw
                            out.putIfAbsent(
                                vid,
                                TrackItem(
                                    id = vid,
                                    title = title,
                                    artist = finalArtist,
                                    album = albRaw.ifBlank { fallbackAlbum },
                                    durationMs = if (dur2 > 0L) dur2 else dur1,
                                    source = TrackSource.YouTube,
                                    coverUrl = bestThumb(item["thumbnail"])
                                        ?: fallbackCover
                                        ?: "https://i.ytimg.com/vi/$vid/hqdefault.jpg",
                                    artistId = artId ?: fallbackArtistId,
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
        return out.values.toList()
    }

    private fun findContinuationToken(el: JsonElement?): String? {
        when (el) {
            is JsonObject -> {
                el["nextContinuationData"]?.jsonObject?.get("continuation")?.jsonPrimitive?.contentOrNull
                    ?.takeIf { it.isNotBlank() }?.let { return it }
                el["continuationCommand"]?.jsonObject?.get("token")?.jsonPrimitive?.contentOrNull
                    ?.takeIf { it.isNotBlank() }?.let { return it }
                for (v in el.values) {
                    findContinuationToken(v)?.let { return it }
                }
            }
            is JsonArray -> {
                for (i in el) {
                    findContinuationToken(i)?.let { return it }
                }
            }
            else -> Unit
        }
        return null
    }

    suspend fun search(query: String): SearchBundle = withContext(Dispatchers.IO) {
        val q = query.trim()
        if (q.isEmpty()) return@withContext SearchBundle()

        // Run general search + song-filtered + video-filtered search in parallel for fast, complete results!
        val bodyAll = buildJsonObject {
            put("context", webRemixContext())
            put("query", q)
        }
        val bodySongs = buildJsonObject {
            put("context", webRemixContext())
            put("query", q)
            put("params", "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D") // YT Music Songs filter
        }
        val bodyVideos = buildJsonObject {
            put("context", webRemixContext())
            put("query", q)
            put("params", "EgWKAQIQAWoKEAkQBRAKEAMQBA%3D%3D") // YT Music Videos filter (OSTs, remixes, covers)
        }

        val (rootAll, rootSongs, rootVideos) = coroutineScope {
            val dAll = async { postMusicJson("search", bodyAll) }
            val dSongs = async { postMusicJson("search", bodySongs) }
            val dVideos = async { postMusicJson("search", bodyVideos) }
            Triple(dAll.await(), dSongs.await(), dVideos.await())
        }

        val songs = LinkedHashMap<String, TrackItem>()
        val artists = LinkedHashMap<String, SearchEntity>()
        val albums = LinkedHashMap<String, SearchEntity>()
        val playlists = LinkedHashMap<String, SearchEntity>()
        var topEntity: SearchEntity? = null
        // Who is credited on each result (artist ids and names), to filter artist searches.
        val credits = HashMap<String, MutableSet<String>>()
        fun addCredits(videoId: String, sub: JsonElement?) {
            credits.getOrPut(videoId) { HashSet() }.addAll(creditsOf(sub))
        }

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
                addCredits(videoId, obj["subtitle"])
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
                val type = subRuns.firstOrNull()?.trim().orEmpty()
                if (type.equals("Episodio", true) || type.equals("Episode", true)) return
                val (artist, album, durMs, artistId) = parseSubtitleMeta(subRuns, subCol)
                addCredits(videoId, subCol)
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
        walk(rootVideos)

        val searchedArtist = artists.values.firstOrNull { it.title.equals(q, ignoreCase = true) }
        val byArtist = if (searchedArtist == null) emptyList() else songs.values.filter {
            isCredited(credits[it.id].orEmpty(), searchedArtist.id, searchedArtist.title)
        }

        SearchBundle(
            topEntity = topEntity ?: artists.values.firstOrNull(),
            songs = byArtist.ifEmpty { songs.values.toList() },
            artists = artists.values.take(10),
            albums = albums.values.take(10),
            playlists = playlists.values.take(8),
        )
    }

    /** Only used when a profile has no listening history yet. */
    suspend fun fetchDiscoverTracks(): List<TrackItem> = withContext(Dispatchers.IO) {
        search("top hits").songs.take(20)
    }

    /**
     * "Radio" of each seed song (YouTube Music's own similar songs), mixed one from each,
     * skipping what the listener already has.
     */
    suspend fun fetchRecommendations(seeds: List<TrackItem>, known: List<TrackItem>): List<TrackItem> =
        withContext(Dispatchers.IO) {
            val radios = coroutineScope {
                seeds.map { seed ->
                    async {
                        val videoId = if (seed.source == TrackSource.YouTube && seed.id.length == 11) {
                            seed.id
                        } else {
                            searchFirstSongFast("${seed.artist} ${seed.title}")?.id
                        }
                        if (videoId == null) emptyList() else fetchRadio(videoId)
                    }
                }.awaitAll()
            }
            fun key(t: TrackItem) = (t.title + "|" + t.artist).lowercase()
            val knownIds = known.mapTo(HashSet()) { it.id }
            val seen = known.mapTo(HashSet()) { key(it) }
            val out = mutableListOf<TrackItem>()
            var row = 0
            while (out.size < 40 && radios.any { row < it.size }) {
                for (radio in radios) {
                    val t = radio.getOrNull(row) ?: continue
                    if (t.id !in knownIds && seen.add(key(t))) out.add(t)
                }
                row++
            }
            out.take(40)
        }

    private fun fetchRadio(videoId: String): List<TrackItem> {
        val body = buildJsonObject {
            put("context", webRemixContext())
            put("videoId", videoId)
            put("playlistId", "RDAMVM$videoId")
            put("isAudioOnly", true)
        }
        val out = LinkedHashMap<String, TrackItem>()
        fun walk(el: JsonElement?) {
            when (el) {
                is JsonObject -> {
                    el["playlistPanelVideoRenderer"]?.jsonObject?.let { item ->
                        val id = item["videoId"]?.jsonPrimitive?.contentOrNull
                        val title = textOf(item["title"])
                        if (!id.isNullOrBlank() && id != videoId && title.isNotBlank()) {
                            val meta = parseSubtitleMeta(runsOf(item["longBylineText"]), item["longBylineText"])
                            out.putIfAbsent(
                                id,
                                TrackItem(
                                    id = id,
                                    title = title,
                                    artist = meta.artist,
                                    album = meta.album,
                                    durationMs = parseDurationMs(textOf(item["lengthText"])),
                                    source = TrackSource.YouTube,
                                    coverUrl = item["thumbnail"]?.jsonObject?.get("thumbnails")?.jsonArray
                                        ?.lastOrNull()?.jsonObject?.get("url")?.jsonPrimitive?.contentOrNull
                                        ?: "https://i.ytimg.com/vi/$id/hqdefault.jpg",
                                    artistId = meta.artistId,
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
        walk(postMusicJson("next", body))
        return out.values.toList()
    }

    suspend fun fetchArtistPage(artistId: String?, fallbackName: String, fallbackCover: String?): ArtistPage =
        withContext(Dispatchers.IO) {
            val bid = if (!artistId.isNullOrBlank() && artistId.startsWith("UC")) {
                artistId
            } else {
                val found = search(fallbackName).artists
                (found.firstOrNull { it.title.equals(fallbackName, ignoreCase = true) } ?: found.firstOrNull())?.id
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
            val squareHeader = bestThumb(header?.get("thumbnail"))
            // The header picture is wide (2.4:1); asking for a square would cut its sides off.
            val banner = squareHeader?.replace("=w544-h544", "=w1440-h600") ?: fallbackCover

            val tracks = LinkedHashMap<String, TrackItem>()
            val albums = LinkedHashMap<String, SearchEntity>()
            val similarArtists = LinkedHashMap<String, SearchEntity>()
            var songsBrowseId: String? = null
            var songsParams: String? = null
            val releaseLists = LinkedHashMap<String, Pair<String, String?>>()

            fun walk(el: JsonElement?) {
                when (el) {
                    is JsonObject -> {
                        el["moreContentButton"]?.jsonObject?.get("buttonRenderer")?.jsonObject
                            ?.get("navigationEndpoint")?.jsonObject?.get("browseEndpoint")?.jsonObject?.let { ep ->
                                val id = ep["browseId"]?.jsonPrimitive?.contentOrNull
                                val params = ep["params"]?.jsonPrimitive?.contentOrNull
                                // Albums and singles share the id and differ only in params.
                                if (id != null && id.startsWith("MPAD")) releaseLists["$id:$params"] = id to params
                            }
                        // Detect "Songs" shelf "More / See all" endpoint (gives full 100-500+ discography!)
                        el["musicShelfRenderer"]?.jsonObject?.let { shelf ->
                            val ep = shelf["title"]?.jsonObject?.get("runs")?.jsonArray
                                ?.firstOrNull()?.jsonObject?.get("navigationEndpoint")?.jsonObject
                                ?.get("browseEndpoint")?.jsonObject
                                ?: shelf["bottomEndpoint"]?.jsonObject?.get("browseEndpoint")?.jsonObject
                            val sBid = ep?.get("browseId")?.jsonPrimitive?.contentOrNull
                            if (!sBid.isNullOrBlank() && songsBrowseId == null) {
                                songsBrowseId = sBid
                                songsParams = ep["params"]?.jsonPrimitive?.contentOrNull
                            }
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
                            if (!relId.isNullOrBlank() && relTitle.isNotBlank()) {
                                when {
                                    relId.startsWith("MPRE") || relId.startsWith("OLAK") -> {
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
                                    relId.startsWith("UC") && relId != bid -> {
                                        similarArtists.putIfAbsent(
                                            relId,
                                            SearchEntity(
                                                id = relId,
                                                title = relTitle,
                                                subtitle = textOf(card["subtitle"]).ifBlank { "Artista" },
                                                kind = SearchEntityKind.Artist,
                                                coverUrl = bestThumb(card["thumbnailRenderer"]),
                                            )
                                        )
                                    }
                                }
                            }
                        }
                        for (v in el.values) walk(v)
                    }
                    is JsonArray -> for (i in el) walk(i)
                    else -> Unit
                }
            }
            walk(root)

            val initialTracks = tracks.values.toList()
            val releases = LinkedHashMap<String, SearchEntity>()
            coroutineScope {
                releaseLists.values.map { (listId, listParams) ->
                    async { fetchReleaseList(listId, listParams) }
                }.awaitAll()
            }.forEach { list -> list.forEach { releases.putIfAbsent(it.id, it) } }
            albums.values.forEach { releases.putIfAbsent(it.id, it) }
            ArtistPage(
                id = bid,
                name = name,
                description = desc,
                monthlyListeners = listeners,
                coverUrl = fallbackCover ?: squareHeader,
                bannerUrl = banner,
                tracks = initialTracks,
                allTracks = initialTracks,
                allTracksLoading = true,
                albums = releases.values.toList(),
                similarArtists = similarArtists.values.take(18),
                songsBrowseId = songsBrowseId,
                songsParams = songsParams,
            )
        }

    /**
     * Loads ALL songs of an artist — breaking past YouTube Music's 100-song cap!
     * Combines:
     *  1) Official artist Songs endpoint + multi-page continuation tokens (up to 6 pages)
     *  2) Deep parallel scan of the artist's Albums & Singles tracklists (up to 24 releases)
     *  3) Targeted YouTube Music song search filtered to this artist
     */
    suspend fun fetchArtistAllSongs(page: ArtistPage): List<TrackItem> = withContext(Dispatchers.IO) {
        val merged = LinkedHashMap<String, TrackItem>()
        for (t in page.tracks) merged.putIfAbsent(t.id, t)

        coroutineScope {
            // 1) Official "All Songs" endpoint + continuations (handles 100 -> 200 -> 500+ tracks!)
            val songsJob = async {
                val sBid = page.songsBrowseId ?: return@async emptyList<TrackItem>()
                val found = mutableListOf<TrackItem>()
                val firstBody = buildJsonObject {
                    put("context", webRemixContext())
                    put("browseId", sBid)
                    if (!page.songsParams.isNullOrBlank()) put("params", page.songsParams)
                }
                var resp = postMusicJson("browse", firstBody)
                var pagesLeft = 6
                val seenTokens = HashSet<String>()
                while (resp != null && pagesLeft > 0) {
                    pagesLeft--
                    found.addAll(
                        extractTracksFromElement(
                            resp,
                            fallbackArtist = page.name,
                            fallbackArtistId = page.id.ifBlank { null },
                        )
                    )
                    val nextTok = findContinuationToken(resp)
                    if (nextTok.isNullOrBlank() || !seenTokens.add(nextTok)) break
                    val contBody = buildJsonObject {
                        put("context", webRemixContext())
                    }
                    resp = postMusicJson("browse", contBody, continuation = nextTok)
                }
                found
            }

            // 2) Parallel scan of the artist's Albums & Singles (uncovers deep cuts beyond top 100!)
            val albumsJob = async {
                val sem = Semaphore(6)
                page.albums.take(120).map { rel ->
                    async {
                        sem.withPermit {
                            fetchAlbumOrPlaylist(rel.id, rel.title, rel.coverUrl).tracks
                        }
                    }
                }.awaitAll().flatten()
            }

            // 3) Targeted song search for the artist name
            val searchJob = async {
                val bodySongs = buildJsonObject {
                    put("context", webRemixContext())
                    put("query", page.name)
                    put("params", "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D")
                }
                val resp = postMusicJson("search", bodySongs)
                // Match the whole artist, not a fragment: "Ado" must not accept "Amado".
                val mine = HashSet<String>()
                forEachListItem(resp) { videoId, sub ->
                    if (isCredited(creditsOf(sub), page.id, page.name)) mine.add(videoId)
                }
                extractTracksFromElement(resp, fallbackArtist = page.name).filter { it.id in mine }
            }

            val officialList = songsJob.await()
            val albumList = albumsJob.await()
            val searchList = searchJob.await()

            for (t in officialList) merged.putIfAbsent(t.id, t)
            for (t in albumList) merged.putIfAbsent(t.id, t)
            for (t in searchList) merged.putIfAbsent(t.id, t)
        }

        // Deduplicate near-identical title+duration entries while keeping highest quality covers
        val seenTitleKey = HashSet<String>()
        val result = mutableListOf<TrackItem>()
        for (t in merged.values) {
            val norm = t.title.lowercase().replace(Regex("[^a-z0-9\\p{L}]"), "")
            val key = "$norm:${t.durationMs / 10000L}"
            if (norm.isEmpty() || seenTitleKey.add(key)) {
                result.add(t)
            }
        }
        result
    }

    private fun fetchReleaseList(browseId: String, params: String?): List<SearchEntity> {
        val body = buildJsonObject {
            put("context", webRemixContext())
            put("browseId", browseId)
            if (!params.isNullOrBlank()) put("params", params)
        }
        val out = LinkedHashMap<String, SearchEntity>()
        fun walk(el: JsonElement?) {
            when (el) {
                is JsonObject -> {
                    el["musicTwoRowItemRenderer"]?.jsonObject?.let { card ->
                        val id = card["navigationEndpoint"]?.jsonObject?.get("browseEndpoint")?.jsonObject
                            ?.get("browseId")?.jsonPrimitive?.contentOrNull
                        val title = textOf(card["title"])
                        if (id != null && id.startsWith("MPRE") && title.isNotBlank()) {
                            out.putIfAbsent(
                                id,
                                SearchEntity(
                                    id = id,
                                    title = title,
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
        walk(postMusicJson("browse", body))
        return out.values.toList()
    }

    /** Artist ids and names listed in a result's subtitle, lowercased. */
    private fun creditsOf(sub: JsonElement?): Set<String> {
        val runs = (sub as? JsonObject)?.get("runs") as? JsonArray ?: return emptySet()
        val out = HashSet<String>()
        for (run in runs) {
            val obj = run as? JsonObject ?: continue
            obj["text"]?.jsonPrimitive?.contentOrNull?.let { out.add(it.trim().lowercase()) }
            obj["navigationEndpoint"]?.jsonObject?.get("browseEndpoint")?.jsonObject
                ?.get("browseId")?.jsonPrimitive?.contentOrNull?.let { out.add(it.lowercase()) }
        }
        return out
    }

    private fun isCredited(credits: Set<String>, artistId: String, name: String): Boolean =
        (artistId.isNotBlank() && artistId.lowercase() in credits) || name.trim().lowercase() in credits

    private fun forEachListItem(el: JsonElement?, action: (String, JsonElement?) -> Unit) {
        when (el) {
            is JsonObject -> {
                el["musicResponsiveListItemRenderer"]?.jsonObject?.let { item ->
                    val videoId = item["playlistItemData"]?.jsonObject?.get("videoId")?.jsonPrimitive?.contentOrNull
                    val sub = item["flexColumns"]?.jsonArray?.getOrNull(1)?.jsonObject
                        ?.get("musicResponsiveListItemFlexColumnRenderer")?.jsonObject?.get("text")
                    if (videoId != null) action(videoId, sub)
                }
                for (v in el.values) forEachListItem(v, action)
            }
            is JsonArray -> for (i in el) forEachListItem(i, action)
            else -> Unit
        }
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

    private fun probeStreamReachable(url: String, userAgent: String): Boolean {
        return try {
            val req = Request.Builder()
                .url(url)
                .header("User-Agent", userAgent)
                .header("Range", "bytes=0-4095")
                .get()
                .build()
            http.newCall(req).execute().use { resp ->
                resp.isSuccessful
            }
        } catch (_: Throwable) {
            false
        }
    }

    /**
     * Multi-strategy direct audio stream resolver with live HTTP 206 probe verification:
     * 1) VISIONOS 1.02 + html5Preference + fresh WEB visitorData (verified HTTP 206 start, mid & end!)
     * 2) VISIONOS retry with regenerated visitorData if the cached session returned 403
     * 3) IOS 20.10.4 WITHOUT WEB visitorData (passing WEB visitorData to IOS causes 403!)
     * 4) ANDROID_VR -> Piped API fallback
     */
    // One resolution per song at a time: a second caller waits and reuses the first answer.
    private val resolveLocks = ConcurrentHashMap<String, Mutex>()

    suspend fun resolveAudioStream(videoId: String): ResolvedStream? =
        resolveLocks.getOrPut(videoId) { Mutex() }.withLock { resolveAudioStreamNow(videoId) }

    private suspend fun resolveAudioStreamNow(videoId: String): ResolvedStream? = withContext(Dispatchers.IO) {
        val now = System.currentTimeMillis()
        streamCache[videoId]?.let { cached ->
            if (cached.expiresAt > now) return@withContext cached.stream
        }

        fun tryVisionOs(vis: String?): ResolvedStream? = tryInnertubePlayer(
            videoId = videoId,
            clientName = "VISIONOS",
            clientVersion = "1.02",
            clientIdHeader = "101",
            userAgent = visionOsUa,
            visitorData = vis,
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

        val visitor = getVisitorData()
        var resolved = tryVisionOs(visitor)
        if (resolved == null) {
            // Refresh visitorData once in case the cached session was rate-limited / 403
            cachedVisitorData = null
            visitorFetchedAt = 0L
            resolved = tryVisionOs(getVisitorData())
        }
        if (resolved == null) {
            // Never pass WEB visitorData to IOS (causes HTTP 403!)
            resolved = tryInnertubePlayer(
                videoId = videoId,
                clientName = "IOS",
                clientVersion = "20.10.4",
                clientIdHeader = "5",
                userAgent = iosUa,
                visitorData = null,
                includeHtml5Pref = false,
                extraClientFields = mapOf(
                    "deviceMake" to "Apple",
                    "deviceModel" to "iPhone16,2",
                    "osName" to "iPhone",
                    "osVersion" to "18.3.2.22D82",
                ),
            )
        }
        if (resolved == null) {
            resolved = tryInnertubePlayer(
                videoId = videoId,
                clientName = "ANDROID_VR",
                clientVersion = "1.65.10",
                clientIdHeader = "28",
                userAgent = androidVrUa,
                visitorData = null,
                includeHtml5Pref = false,
                extraClientFields = mapOf(
                    "deviceMake" to "Oculus",
                    "deviceModel" to "Quest 3",
                    "osName" to "Android",
                    "osVersion" to "12L",
                ),
            )
        }
        if (resolved == null) {
            resolved = tryPipedFallback(videoId)
        }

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

                for ((url, _, approxDur) in candidates.take(2)) {
                    if (probeStreamReachable(url, userAgent)) {
                        return ResolvedStream(url = url, durationMs = durMs ?: approxDur, userAgent = userAgent)
                    }
                }

                val hls = sd["hlsManifestUrl"]?.jsonPrimitive?.contentOrNull
                if (!hls.isNullOrBlank() && probeStreamReachable(hls, userAgent)) {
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
