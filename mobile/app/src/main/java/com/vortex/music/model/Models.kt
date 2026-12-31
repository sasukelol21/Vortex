package com.vortex.music.model

import kotlinx.serialization.Serializable
import java.io.ByteArrayOutputStream
import java.util.zip.Inflater

@Serializable
enum class TrackSource {
    YouTube,
    SoundCloud,
    Local,
}

@Serializable
data class TrackItem(
    val id: String,
    val title: String,
    val artist: String,
    val album: String = "",
    val durationMs: Long = 0L,
    val source: TrackSource = TrackSource.YouTube,
    val coverUrl: String? = null,
    val localUri: String? = null,
    val artistId: String? = null,
) {
    fun bestCoverUrl(): String? {
        if (!coverUrl.isNullOrBlank()) return coverUrl
        if (source == TrackSource.YouTube && id.length == 11) {
            return "https://i.ytimg.com/vi/$id/hqdefault.jpg"
        }
        return null
    }
}

enum class SearchEntityKind {
    Artist,
    Album,
    Playlist,
}

data class SearchEntity(
    val id: String,
    val title: String,
    val subtitle: String,
    val kind: SearchEntityKind,
    val coverUrl: String?,
)

data class SearchBundle(
    val topEntity: SearchEntity? = null,
    val songs: List<TrackItem> = emptyList(),
    val soundCloudSongs: List<TrackItem> = emptyList(),
    val artists: List<SearchEntity> = emptyList(),
    val albums: List<SearchEntity> = emptyList(),
    val playlists: List<SearchEntity> = emptyList(),
)

data class ArtistPage(
    val id: String,
    val name: String,
    val description: String = "",
    val monthlyListeners: String = "",
    val coverUrl: String? = null,
    val bannerUrl: String? = null,
    val tracks: List<TrackItem> = emptyList(),
    val allTracks: List<TrackItem> = emptyList(),
    val allTracksLoading: Boolean = false,
    val albums: List<SearchEntity> = emptyList(),
    val similarArtists: List<SearchEntity> = emptyList(),
    val songsBrowseId: String? = null,
    val songsParams: String? = null,
)

data class AlbumPage(
    val id: String,
    val title: String,
    val subtitle: String = "",
    val coverUrl: String? = null,
    val tracks: List<TrackItem> = emptyList(),
)

@Serializable
data class Playlist(
    val id: String,
    val title: String,
    val tracks: List<TrackItem> = emptyList(),
    val createdAt: Long = System.currentTimeMillis(),
)

data class LyricLine(
    val timeMs: Long,
    val text: String,
)

@Serializable
enum class RepeatMode {
    Off,
    All,
    One,
}

@Serializable
enum class ThemeMode {
    Dark,
    Light,
}

@Serializable
enum class AppLanguage {
    Es,
    En,
}

@Serializable
enum class VortexThemeId(val displayName: String, val enName: String, val isPurple: Boolean) {
    Violet("Violeta", "Violet", true),
    Velvet("Terciopelo", "Velvet", true),
    Lavender("Lavanda", "Lavender", true),
    Orchid("Orquídea", "Orchid", true),
    Plum("Ciruela", "Plum", true),
    Nebula("Nebulosa", "Nebula", true),
    Lilac("Lila", "Lilac", true),
    Amethyst("Amatista", "Amethyst", true),
    Obsidian("Obsidiana", "Obsidian", true),
    Slate("Pizarra", "Slate", false),
    Emerald("Esmeralda", "Emerald", false),
    Crimson("Carmesí", "Crimson", false),
    Rose("Rosa Neón", "Neon Rose", false),
    Coral("Coral", "Coral", false),
    Sunset("Atardecer", "Sunset", false),
    Gold("Oro", "Gold", false),
    Sage("Salvia", "Sage", false),
    Teal("Turquesa", "Teal", false),
    Cyan("Cian Eléctrico", "Electric Cyan", false),
    Cobalt("Cobalto", "Cobalt", false),
    Boreal("Boreal", "Boreal", false),
    Midnight("Medianoche", "Midnight", false),
    Cherry("Cereza", "Cherry", false),
    Mint("Menta", "Mint", false),
    Sand("Arena", "Sand", false),
    PureBlack("Negro puro", "Pure black", false);

    fun label(lang: AppLanguage): String = if (lang == AppLanguage.En) enName else displayName
}

/** Full looks. Classic keeps the colour themes; the others replace them. */
@Serializable
enum class AppStyle {
    Classic,
    YellowGlass,
    DarkRed,
    Custom,
}

@Serializable
enum class CardStyle {
    Glass,
    Solid,
    Minimal,
}

@Serializable
data class CustomStyle(
    val accent: Long = 0xFF2FD18B,
    val background: Long = 0xFF0B1512,
    val cards: CardStyle = CardStyle.Glass,
    val cardOpacity: Float = 0.7f,
    val corners: Float = 1.0f,
    val textScale: Float = 1.0f,
)

@Serializable
data class BackupProfile(
    val profile: UserProfile,
    val state: PersistedState,
)

@Serializable
data class BackupFile(
    val app: String = "vortex",
    val version: Int = 1,
    val profiles: List<BackupProfile> = emptyList(),
)

@Serializable
data class AppSettings(
    val language: AppLanguage = AppLanguage.Es,
    val themeId: VortexThemeId = VortexThemeId.Violet,
    val themeMode: ThemeMode = ThemeMode.Dark,
    val auroraEnabled: Boolean = true,
    val shuffle: Boolean = false,
    val repeat: RepeatMode = RepeatMode.Off,
    val speed: Float = 1.0f,
    val pitch: Float = 1.0f,
    val eqEnabled: Boolean = false,
    val eqPreset: String = "Plano",
    val eqBands: List<Float> = listOf(0f, 0f, 0f, 0f, 0f),
    val style: AppStyle = AppStyle.Classic,
    val custom: CustomStyle = CustomStyle(),
    val wallpaperPath: String? = null,
    val wallpaperDim: Float = 0.55f,
    val wallpaperBlur: Float = 0f,
    val animationsEnabled: Boolean = true,
)

@Serializable
data class StatsData(
    val totalListenedMs: Long = 0L,
    val totalPlays: Int = 0,
    val playsByArtist: Map<String, Int> = emptyMap(),
    val playsByTrack: Map<String, Int> = emptyMap(),
)

@Serializable
data class UserProfile(
    val id: String,
    val name: String,
    val colorHex: Long = 0xFFA77BFF,
    val avatarUrl: String? = null,
    val avatarArtist: String? = null,
)

@Serializable
data class ProfileIndex(
    val profiles: List<UserProfile> = emptyList(),
    val activeProfileId: String? = null,
    val askOnLaunch: Boolean = true,
)

@Serializable
data class PersistedState(
    val settings: AppSettings = AppSettings(),
    val likedTracks: List<TrackItem> = emptyList(),
    val playlists: List<Playlist> = emptyList(),
    val history: List<TrackItem> = emptyList(),
    val recentSearches: List<String> = emptyList(),
    val stats: StatsData = StatsData(),
)

data class EqPresetDef(
    val name: String,
    val enName: String,
    val bandsDb: List<Float>, // 5 normalized bands: 60Hz, 230Hz, 910Hz, 3.6kHz, 14kHz (-12..+12 dB)
) {
    fun label(lang: AppLanguage): String = if (lang == AppLanguage.En) enName else name
}

val MOBILE_EQ_PRESETS = listOf(
    EqPresetDef("Plano", "Flat", listOf(0f, 0f, 0f, 0f, 0f)),
    EqPresetDef("Graves+", "Bass+", listOf(6f, 3.5f, 0f, -0.5f, 1f)),
    EqPresetDef("Voces", "Vocals", listOf(-2.5f, 1f, 4f, 3f, 0.5f)),
    EqPresetDef("Electrónica", "Electronic", listOf(5f, 2f, -1f, 2.5f, 4.5f)),
    EqPresetDef("Rock", "Rock", listOf(4f, 1.5f, -1f, 2.5f, 4f)),
    EqPresetDef("Hip-hop", "Hip-hop", listOf(6.5f, 3f, -1f, 1.5f, 2.5f)),
    EqPresetDef("Acústica", "Acoustic", listOf(2f, 1f, 1.5f, 2.5f, 3f)),
    EqPresetDef("Noche", "Late Night", listOf(-3f, 0.5f, 2f, 1f, -2.5f)),
)

/**
 * 100% compatible encoder & decoder for Vortex Desktop & Nuvo `vortex://share?id=...` / `nuvo://share?id=...` links!
 */
object ShareLinkCodec {
    private const val B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"

    private fun b64Val(c: Char): Int? = when (c) {
        in 'A'..'Z' -> c.code - 'A'.code
        in 'a'..'z' -> c.code - 'a'.code + 26
        in '0'..'9' -> c.code - '0'.code + 52
        '-' -> 62
        '_' -> 63
        else -> null
    }

    private fun toBase64Url(bytes: ByteArray): String {
        val sb = StringBuilder((bytes.size * 4 + 2) / 3)
        var i = 0
        while (i < bytes.size) {
            val b0 = bytes[i].toInt() and 0xFF
            val b1 = if (i + 1 < bytes.size) bytes[i + 1].toInt() and 0xFF else 0
            val b2 = if (i + 2 < bytes.size) bytes[i + 2].toInt() and 0xFF else 0
            val n = (b0 shl 16) or (b1 shl 8) or b2
            val rem = bytes.size - i
            val chars = when {
                rem >= 3 -> 4
                rem == 2 -> 3
                else -> 2
            }
            for (c in 0 until chars) {
                sb.append(B64[(n shr (18 - 6 * c)) and 63])
            }
            i += 3
        }
        return sb.toString()
    }

    private fun fromBase64Url(text: String): ByteArray? {
        if (text.length % 4 == 1) return null
        val out = ByteArrayOutputStream()
        var acc = 0
        var bits = 0
        for (ch in text) {
            val v = b64Val(ch) ?: return null
            acc = (acc shl 6) or v
            bits += 6
            if (bits >= 8) {
                bits -= 8
                out.write((acc shr bits) and 0xFF)
            }
            acc = acc and ((1 shl bits) - 1)
        }
        return if (acc == 0) out.toByteArray() else null
    }

    private fun isYouTubeId(id: String): Boolean =
        id.length == 11 && id.all { b64Val(it) != null }

    private fun packYouTubeId(id: String): ByteArray? {
        if (!isYouTubeId(id)) return null
        val vals = id.map { b64Val(it) ?: return null }
        if ((vals[10] and 3) != 0) return null
        val out = ByteArray(8)
        var acc = 0
        var bits = 0
        var o = 0
        for (v in vals) {
            acc = (acc shl 6) or v
            bits += 6
            while (bits >= 8 && o < 8) {
                bits -= 8
                out[o++] = ((acc shr bits) and 0xFF).toByte()
            }
            acc = acc and ((1 shl bits) - 1)
        }
        return out
    }

    private fun unpackYouTubeId(bytes: ByteArray, offset: Int): String {
        val sb = StringBuilder(11)
        var acc = 0
        var bits = 0
        for (k in 0 until 8) {
            acc = (acc shl 8) or (bytes[offset + k].toInt() and 0xFF)
            bits += 8
            while (bits >= 6) {
                bits -= 6
                sb.append(B64[(acc shr bits) and 63])
            }
            acc = acc and ((1 shl bits) - 1)
        }
        sb.append(B64[(acc shl 2) and 63])
        return sb.toString()
    }

    private fun writeVarInt(out: ByteArrayOutputStream, value: Int) {
        var v = value
        while (v >= 0x80) {
            out.write((v and 0x7F) or 0x80)
            v = v ushr 7
        }
        out.write(v)
    }

    private fun readVarInt(buf: ByteArray, posRef: IntArray): Int? {
        var out = 0
        var shift = 0
        while (posRef[0] < buf.size) {
            val b = buf[posRef[0]++].toInt() and 0xFF
            out = out or ((b and 0x7F) shl shift)
            if ((b and 0x80) == 0) return out
            shift += 7
            if (shift > 28) return null
        }
        return null
    }

    fun encodeTrackShare(track: TrackItem): String {
        val out = ByteArrayOutputStream()
        out.write(1 shl 4) // version 1, uncompressed
        writeVarInt(out, 1) // 1 track

        val scNum = if (track.source == TrackSource.SoundCloud) {
            track.id.removePrefix("sc:").toIntOrNull()?.takeIf { it > 0 }
        } else null
        val packed = if (track.source == TrackSource.YouTube) packYouTubeId(track.id) else null
        val kind = when {
            packed != null -> 1
            scNum != null -> 2
            else -> 0
        }
        val names = "${track.artist.trim()}\t${track.title.trim()}".toByteArray(Charsets.UTF_8)
        val durSec = (track.durationMs / 1000L).toInt().coerceIn(0, 86400)

        var tag = kind or 4 // TAG_NAMES
        if (durSec > 0) tag = tag or 8 // TAG_DURATION
        out.write(tag)
        if (packed != null) out.write(packed) else if (scNum != null) writeVarInt(out, scNum)
        writeVarInt(out, names.size)
        out.write(names)
        if (durSec > 0) writeVarInt(out, durSec)

        val token = toBase64Url(out.toByteArray())
        return "${track.artist} - ${track.title}\nAbrir en Vortex: vortex://share?id=$token"
    }

    private const val MAX_SHARE_RAW_CHARS = 65_536
    private const val MAX_SHARE_PAYLOAD_BYTES = 2 * 1024 * 1024 // 2 MB anti zip-bomb limit
    private val YT_ID_REGEX = Regex("^[A-Za-z0-9_-]{11}$")

    fun decodeShareLink(raw: String): List<TrackItem>? {
        if (raw.length > MAX_SHARE_RAW_CHARS) return null
        val idx = raw.indexOf("vortex://share?id=").takeIf { it >= 0 }
            ?: raw.indexOf("nuvo://share?id=").takeIf { it >= 0 }
            ?: return null
        val start = raw.indexOf("id=", idx) + 3
        if (start < 3 || start >= raw.length) return null
        val token = raw.substring(start).takeWhile { b64Val(it) != null }
        if (token.isEmpty() || token.length > MAX_SHARE_RAW_CHARS) return null
        val bytes = fromBase64Url(token) ?: return null
        if (bytes.isEmpty()) return null

        val header = bytes[0].toInt() and 0xFF
        val version = header ushr 4
        if (version != 1) return null
        val deflated = (header and 1) != 0

        val payload = if (deflated) {
            val inflater = Inflater(true)
            try {
                inflater.setInput(bytes, 1, bytes.size - 1)
                val bos = ByteArrayOutputStream()
                val tmp = ByteArray(4096)
                var totalOut = 0
                while (!inflater.finished()) {
                    val n = inflater.inflate(tmp)
                    if (n == 0) {
                        if (inflater.needsInput() || inflater.needsDictionary()) break
                        break
                    }
                    totalOut += n
                    if (totalOut > MAX_SHARE_PAYLOAD_BYTES) return null
                    bos.write(tmp, 0, n)
                }
                bos.toByteArray()
            } catch (_: Throwable) {
                return null
            } finally {
                inflater.end()
            }
        } else {
            if (bytes.size - 1 > MAX_SHARE_PAYLOAD_BYTES) return null
            bytes.copyOfRange(1, bytes.size)
        }

        val pos = intArrayOf(0)
        val count = readVarInt(payload, pos) ?: return null
        val tracks = mutableListOf<TrackItem>()
        for (i in 0 until count.coerceAtMost(200)) {
            if (pos[0] >= payload.size) break
            val tag = payload[pos[0]++].toInt() and 0xFF
            val kind = tag and 3
            val hasNames = (tag and 4) != 0
            val hasDur = (tag and 8) != 0

            var ytId: String? = null
            var scId: String? = null
            when (kind) {
                1 -> {
                    if (pos[0] + 8 > payload.size) return tracks
                    val candidate = unpackYouTubeId(payload, pos[0])
                    if (candidate != null && YT_ID_REGEX.matches(candidate)) {
                        ytId = candidate
                    }
                    pos[0] += 8
                }
                2 -> {
                    val num = readVarInt(payload, pos)
                    if (num != null && num > 0) scId = "sc:$num"
                }
            }

            var artist = "Artista"
            var title = "Canción compartida"
            if (hasNames) {
                val len = readVarInt(payload, pos) ?: break
                if (len < 0 || len > 1024 || pos[0] + len > payload.size) break
                val text = String(payload, pos[0], len, Charsets.UTF_8)
                pos[0] += len
                val parts = text.split('\t', limit = 2)
                if (parts.size == 2) {
                    artist = parts[0].trim().take(200).ifBlank { "Artista" }
                    title = parts[1].trim().take(200).ifBlank { "Sin título" }
                } else if (text.isNotBlank()) {
                    title = text.trim().take(200)
                }
            }
            val durSec = if (hasDur) (readVarInt(payload, pos) ?: 0) else 0
            if (ytId != null) {
                tracks.add(
                    TrackItem(
                        id = ytId,
                        title = title,
                        artist = artist,
                        durationMs = durSec * 1000L,
                        source = TrackSource.YouTube,
                        coverUrl = "https://i.ytimg.com/vi/$ytId/hqdefault.jpg",
                    )
                )
            } else if (scId != null) {
                tracks.add(
                    TrackItem(
                        id = scId,
                        title = title,
                        artist = artist,
                        durationMs = durSec * 1000L,
                        source = TrackSource.SoundCloud,
                    )
                )
            }
        }
        return tracks.takeIf { it.isNotEmpty() }
    }
}
