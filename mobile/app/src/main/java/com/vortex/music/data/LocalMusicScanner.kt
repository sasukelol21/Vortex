package com.vortex.music.data

import android.content.ContentUris
import android.content.Context
import android.net.Uri
import android.provider.MediaStore
import com.vortex.music.model.TrackItem
import com.vortex.music.model.TrackSource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

object LocalMusicScanner {
    suspend fun scan(context: Context): List<TrackItem> = withContext(Dispatchers.IO) {
        val result = mutableListOf<TrackItem>()
        val collection = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
        val projection = arrayOf(
            MediaStore.Audio.Media._ID,
            MediaStore.Audio.Media.TITLE,
            MediaStore.Audio.Media.ARTIST,
            MediaStore.Audio.Media.ALBUM,
            MediaStore.Audio.Media.ALBUM_ID,
            MediaStore.Audio.Media.DURATION,
            MediaStore.Audio.Media.IS_MUSIC,
        )
        val selection = "${MediaStore.Audio.Media.IS_MUSIC} != 0 AND ${MediaStore.Audio.Media.DURATION} > 10000"
        val sortOrder = "${MediaStore.Audio.Media.DATE_ADDED} DESC"

        try {
            context.contentResolver.query(collection, projection, selection, null, sortOrder)?.use { cursor ->
                val idCol = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media._ID)
                val titleCol = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.TITLE)
                val artistCol = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ARTIST)
                val albumCol = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ALBUM)
                val albumIdCol = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ALBUM_ID)
                val durCol = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.DURATION)

                val artBase = Uri.parse("content://media/external/audio/albumart")
                while (cursor.moveToNext()) {
                    val mediaId = cursor.getLong(idCol)
                    val title = cursor.getString(titleCol)?.trim().orEmpty().ifEmpty { "Sin título" }
                    val rawArtist = cursor.getString(artistCol)?.trim().orEmpty()
                    val artist = if (rawArtist.isEmpty() || rawArtist == "<unknown>") "Artista desconocido" else rawArtist
                    val album = cursor.getString(albumCol)?.trim().orEmpty()
                    val albumId = cursor.getLong(albumIdCol)
                    val durMs = cursor.getLong(durCol).coerceAtLeast(0L)
                    val contentUri = ContentUris.withAppendedId(collection, mediaId).toString()
                    val artUri = if (albumId > 0L) ContentUris.withAppendedId(artBase, albumId).toString() else null

                    result.add(
                        TrackItem(
                            id = "local:$mediaId",
                            title = title,
                            artist = artist,
                            album = album,
                            durationMs = durMs,
                            source = TrackSource.Local,
                            coverUrl = artUri,
                            localUri = contentUri,
                        )
                    )
                }
            }
        } catch (_: SecurityException) {
            // Permission not granted yet
        } catch (_: Throwable) {
            // Ignore malformed MediaStore row
        }
        result
    }
}
