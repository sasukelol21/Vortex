package com.vortex.music.data

import android.content.Context
import com.vortex.music.model.TrackItem
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.net.URI
import java.util.concurrent.TimeUnit

/**
 * Songs saved for offline listening. They live in noBackupFilesDir so they never count
 * against Android's small automatic backup, and are shared by all profiles.
 */
class DownloadStore(context: Context) {
    private val dir = File(context.noBackupFilesDir, "downloads")
    private val indexFile = File(dir, "index.json")
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        coerceInputValues = true
    }
    private val serializer = ListSerializer(TrackItem.serializer())
    private val indexLock = Mutex()
    private val http = OkHttpClient.Builder()
        .connectTimeout(15, TimeUnit.SECONDS)
        .readTimeout(25, TimeUnit.SECONDS)
        .build()

    private fun fileFor(trackId: String): File =
        File(dir, trackId.replace(Regex("[^A-Za-z0-9_-]"), "_") + ".audio")

    /** The saved audio of a song, or null if it is not downloaded. */
    fun localFile(trackId: String): File? = fileFor(trackId).takeIf { it.isFile && it.length() > 0L }

    suspend fun load(): List<TrackItem> = indexLock.withLock {
        withContext(Dispatchers.IO) {
            try {
                json.decodeFromString(serializer, indexFile.readText(Charsets.UTF_8))
                    .filter { localFile(it.id) != null }
            } catch (_: Throwable) {
                emptyList()
            }
        }
    }

    suspend fun saveIndex(tracks: List<TrackItem>): Unit = indexLock.withLock {
        withContext(Dispatchers.IO) {
            try {
                dir.mkdirs()
                val tmp = File(dir, "index.json.tmp")
                tmp.writeText(json.encodeToString(serializer, tracks), Charsets.UTF_8)
                if (!tmp.renameTo(indexFile)) {
                    indexFile.writeText(tmp.readText(Charsets.UTF_8), Charsets.UTF_8)
                    tmp.delete()
                }
            } catch (_: Throwable) {
            }
        }
    }

    suspend fun delete(trackId: String) = withContext(Dispatchers.IO) {
        fileFor(trackId).delete()
        Unit
    }

    /** Downloads into a temporary file first, so a cut download never looks complete. */
    suspend fun download(trackId: String, url: String, userAgent: String, isHls: Boolean): Unit =
        withContext(Dispatchers.IO) {
            dir.mkdirs()
            val part = File(dir, fileFor(trackId).name + ".part")
            try {
                part.outputStream().use { out ->
                    when {
                        isHls -> downloadHls(url, userAgent, out)
                        url.contains("googlevideo.com") -> downloadInChunks(url, userAgent, out)
                        else -> copy(url, userAgent, out)
                    }
                }
                if (part.length() <= 0L) throw IOException("Empty download")
                if (!part.renameTo(fileFor(trackId))) throw IOException("Could not save the file")
            } finally {
                part.delete()
            }
        }

    private fun request(url: String, userAgent: String) =
        Request.Builder().url(url).header("User-Agent", userAgent)

    private fun copy(url: String, userAgent: String, out: OutputStream) {
        http.newCall(request(url, userAgent).build()).execute().use { resp ->
            if (!resp.isSuccessful) throw IOException("HTTP ${resp.code}")
            val body = resp.body ?: throw IOException("Empty body")
            body.byteStream().copyTo(out)
        }
    }

    /** YouTube only serves bounded ranges, the same as during playback. */
    private suspend fun downloadInChunks(url: String, userAgent: String, out: OutputStream): Unit =
        withContext(Dispatchers.IO) {
            val chunk = 512L * 1024L
            var total = Regex("[?&]clen=(\\d+)").find(url)?.groupValues?.get(1)?.toLongOrNull() ?: -1L
            var pos = 0L
            var failures = 0
            while (total < 0L || pos < total) {
                ensureActive()
                val end = if (total > 0L) minOf(pos + chunk, total) - 1L else pos + chunk - 1L
                val bytes = try {
                    http.newCall(request(url, userAgent).header("Range", "bytes=$pos-$end").build())
                        .execute().use { resp ->
                            if (resp.code != 206) throw IOException("HTTP ${resp.code}")
                            if (total < 0L) {
                                total = resp.header("Content-Range")?.substringAfter('/', "")?.toLongOrNull()
                                    ?: throw IOException("Unknown length")
                            }
                            resp.body?.bytes() ?: throw IOException("Empty body")
                        }
                } catch (e: IOException) {
                    failures += 1
                    if (failures >= 4) throw e
                    kotlinx.coroutines.delay(1_000L * failures)
                    continue
                }
                if (bytes.isEmpty()) throw IOException("Empty chunk")
                out.write(bytes)
                pos += bytes.size
                failures = 0
            }
        }

    private suspend fun downloadHls(url: String, userAgent: String, out: OutputStream): Unit =
        withContext(Dispatchers.IO) {
            fun text(u: String): String =
                http.newCall(request(u, userAgent).build()).execute().use { resp ->
                    if (!resp.isSuccessful) throw IOException("HTTP ${resp.code}")
                    resp.body?.string() ?: throw IOException("Empty playlist")
                }

            var base = url
            var lines = text(base).lines().map { it.trim() }
            if (lines.any { it.startsWith("#EXT-X-STREAM-INF") }) {
                base = URI(base).resolve(lines.first { it.isNotEmpty() && !it.startsWith("#") }).toString()
                lines = text(base).lines().map { it.trim() }
            }
            if (lines.any { it.startsWith("#EXT-X-KEY") && !it.contains("METHOD=NONE") }) {
                throw IOException("Protected stream")
            }
            if (lines.none { it == "#EXT-X-ENDLIST" }) throw IOException("Incomplete playlist")
            val init = lines.firstOrNull { it.startsWith("#EXT-X-MAP") }
                ?.let { Regex("URI=\"([^\"]+)\"").find(it)?.groupValues?.get(1) }
            val parts = listOfNotNull(init) + lines.filter { it.isNotEmpty() && !it.startsWith("#") }
            for (p in parts) {
                ensureActive()
                copy(URI(base).resolve(p).toString(), userAgent, out)
            }
        }
}
