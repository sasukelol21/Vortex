package com.vortex.music.player

import android.content.Context
import android.net.Uri
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.BaseDataSource
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.okhttp.OkHttpDataSource
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import java.io.IOException
import java.io.InputStream
import kotlin.math.min

/**
 * YouTube's `googlevideo.com` CDN rejects open-ended HTTP requests (`Range: bytes=0-`) with HTTP 403,
 * while serving bounded 512 KB chunks (`&range=start-end`) at full speed with HTTP 200!
 *
 * This Media3 DataSource transparently chunks all `googlevideo.com` requests into bounded 512 KB windows
 * with full seek support, and delegates local (`content://`) & other URLs directly to DefaultDataSource.
 */
@OptIn(UnstableApi::class)
class VortexChunkedDataSource(
    private val context: Context,
    private val okHttp: OkHttpClient,
    private val userAgentProvider: (Uri) -> String,
) : BaseDataSource(/* isNetwork = */ true) {

    companion object {
        private const val CHUNK_BYTES: Long = 512L * 1024L // 512 KB bounded chunks (verified HTTP 206 start-to-end)
        private const val MAX_RETRIES = 3
    }

    private var delegate: DataSource? = null
    private var currentUri: Uri? = null
    private var baseUrl: String = ""
    private var totalLength: Long = C.LENGTH_UNSET.toLong()
    private var currentPos: Long = 0L
    private var bytesRemaining: Long = 0L
    private var activeResponse: Response? = null
    private var activeStream: InputStream? = null
    private var openedChunked: Boolean = false

    override fun open(dataSpec: DataSpec): Long {
        val uri = dataSpec.uri
        val host = uri.host.orEmpty()
        if (!host.contains("googlevideo.com", ignoreCase = true)) {
            val httpFactory = OkHttpDataSource.Factory(okHttp).setUserAgent(userAgentProvider(uri))
            val def = DefaultDataSource.Factory(context, httpFactory).createDataSource()
            delegate = def
            return def.open(dataSpec)
        }

        transferInitializing(dataSpec)
        currentUri = uri
        baseUrl = stripExistingRange(uri.toString())
        currentPos = dataSpec.position

        // Parse exact total length from YouTube's `clen=` query parameter if present
        val clen = uri.getQueryParameter("clen")?.toLongOrNull()
        totalLength = clen ?: C.LENGTH_UNSET.toLong()

        bytesRemaining = when {
            dataSpec.length != C.LENGTH_UNSET.toLong() -> dataSpec.length
            totalLength != C.LENGTH_UNSET.toLong() -> (totalLength - currentPos).coerceAtLeast(0L)
            else -> C.LENGTH_UNSET.toLong()
        }

        // Open first bounded chunk immediately (with automatic retries)
        openNextChunk(dataSpec)

        if (bytesRemaining == C.LENGTH_UNSET.toLong() && totalLength != C.LENGTH_UNSET.toLong()) {
            bytesRemaining = (totalLength - currentPos).coerceAtLeast(0L)
        }

        openedChunked = true
        transferStarted(dataSpec)
        return bytesRemaining
    }

    private fun openNextChunk(dataSpec: DataSpec?) {
        closeActiveResponse()

        val remainingBound = if (dataSpec != null && dataSpec.length != C.LENGTH_UNSET.toLong()) {
            dataSpec.length
        } else if (bytesRemaining > 0L) {
            bytesRemaining
        } else {
            CHUNK_BYTES
        }

        val maxLen = min(CHUNK_BYTES, remainingBound)
        var chunkEnd = currentPos + maxLen - 1L
        if (totalLength != C.LENGTH_UNSET.toLong() && chunkEnd >= totalLength) {
            chunkEnd = totalLength - 1L
        }
        if (chunkEnd < currentPos) {
            return
        }

        val ua = userAgentProvider(currentUri ?: Uri.EMPTY)
        var lastError: IOException? = null
        for (attempt in 0 until MAX_RETRIES) {
            if (attempt > 0) {
                try {
                    Thread.sleep(250L * attempt * attempt)
                } catch (_: InterruptedException) {
                    Thread.currentThread().interrupt()
                    throw IOException("Interrupted while retrying YouTube chunk")
                }
            }
            try {
                // On retry #1+, also try `&range=start-end` query param (some googlevideo edges reject HTTP Range header)
                val req = if (attempt == 1) {
                    val sep = if (baseUrl.contains('?')) '&' else '?'
                    Request.Builder()
                        .url("$baseUrl${sep}range=$currentPos-$chunkEnd")
                        .header("User-Agent", ua)
                        .get()
                        .build()
                } else {
                    Request.Builder()
                        .url(baseUrl)
                        .header("User-Agent", ua)
                        .header("Range", "bytes=$currentPos-$chunkEnd")
                        .get()
                        .build()
                }

                val resp = okHttp.newCall(req).execute()
                if (!resp.isSuccessful) {
                    val code = resp.code
                    resp.close()
                    lastError = IOException("YouTube chunk HTTP $code at range=$currentPos-$chunkEnd")
                    continue
                }

                // If `clen` was missing, infer total length from Content-Range
                if (totalLength == C.LENGTH_UNSET.toLong()) {
                    val cr = resp.header("Content-Range")
                    val parsedTotal = cr?.substringAfter('/', "")?.toLongOrNull()
                    if (parsedTotal != null && parsedTotal > 0L) {
                        totalLength = parsedTotal
                    }
                }

                val body = resp.body
                if (body == null) {
                    resp.close()
                    lastError = IOException("Empty YouTube chunk body")
                    continue
                }
                activeResponse = resp
                activeStream = body.byteStream()
                return
            } catch (e: IOException) {
                lastError = e
            }
        }
        throw lastError ?: IOException("Failed to fetch YouTube chunk at $currentPos-$chunkEnd")
    }

    override fun read(buffer: ByteArray, offset: Int, readLength: Int): Int {
        delegate?.let { return it.read(buffer, offset, readLength) }
        if (readLength == 0) return 0
        if (bytesRemaining == 0L) return C.RESULT_END_OF_INPUT
        if (totalLength != C.LENGTH_UNSET.toLong() && currentPos >= totalLength) {
            return C.RESULT_END_OF_INPUT
        }

        val toRead = if (bytesRemaining != C.LENGTH_UNSET.toLong()) {
            min(readLength.toLong(), bytesRemaining).toInt()
        } else {
            readLength
        }

        // A dropped or empty chunk is requested again; ending here would cut the song short.
        var failures = 0
        var emptyChunks = 0
        while (true) {
            var stream = activeStream
            if (stream == null) {
                openNextChunk(null)
                stream = activeStream ?: return C.RESULT_END_OF_INPUT
            }

            val n = try {
                stream.read(buffer, offset, toRead)
            } catch (e: IOException) {
                closeActiveResponse()
                failures += 1
                if (failures >= 3) throw e
                continue
            }

            if (n > 0) {
                currentPos += n
                if (bytesRemaining != C.LENGTH_UNSET.toLong()) {
                    bytesRemaining = (bytesRemaining - n).coerceAtLeast(0L)
                }
                bytesTransferred(n)
                return n
            }

            // Current bounded chunk finished — check if we truly reached EOF or need next chunk
            closeActiveResponse()
            if (bytesRemaining == 0L) return C.RESULT_END_OF_INPUT
            if (totalLength != C.LENGTH_UNSET.toLong() && currentPos >= totalLength) {
                return C.RESULT_END_OF_INPUT
            }
            emptyChunks += 1
            if (emptyChunks >= 3) {
                if (totalLength == C.LENGTH_UNSET.toLong()) return C.RESULT_END_OF_INPUT
                throw IOException("YouTube stream stopped early at $currentPos")
            }
        }
    }

    override fun getUri(): Uri? = delegate?.uri ?: currentUri

    override fun close() {
        delegate?.let {
            try {
                it.close()
            } finally {
                delegate = null
            }
            return
        }
        closeActiveResponse()
        currentUri = null
        if (openedChunked) {
            openedChunked = false
            transferEnded()
        }
    }

    private fun closeActiveResponse() {
        try {
            activeStream?.close()
        } catch (_: Throwable) {
        }
        try {
            activeResponse?.close()
        } catch (_: Throwable) {
        }
        activeStream = null
        activeResponse = null
    }

    private fun stripExistingRange(url: String): String =
        url.replace(Regex("[&?]range=[^&]*"), "")

    class Factory(
        private val context: Context,
        private val okHttp: OkHttpClient,
        private val userAgentProvider: (Uri) -> String,
    ) : DataSource.Factory {
        override fun createDataSource(): DataSource =
            VortexChunkedDataSource(context, okHttp, userAgentProvider)
    }
}
