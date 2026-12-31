package com.vortex.music.data

import com.vortex.music.model.BackupFile
import android.content.Context
import com.vortex.music.model.PersistedState
import com.vortex.music.model.ProfileIndex
import com.vortex.music.model.TrackItem
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File

/** Last queue and position, so playback can continue after a reboot or a swipe-away. */
@Serializable
data class ResumeState(
    val profileId: String,
    val queue: List<TrackItem>,
    val index: Int,
    val positionMs: Long,
)

class VortexStore(private val context: Context) {
    private val resumeFile = File(context.filesDir, "vortex_resume.json")
    private val legacyFile = File(context.filesDir, "vortex_mobile_state.json")
    private val indexFile = File(context.filesDir, "vortex_profiles.json")
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        prettyPrint = false
        // An unknown value (e.g. a newer theme name) falls back to the default instead of failing.
        coerceInputValues = true
    }

    fun encodeBackup(backup: BackupFile): String = json.encodeToString(backup)

    fun decodeBackup(text: String): BackupFile = json.decodeFromString<BackupFile>(text)

    // One lock for every read/write/delete. It is fair, so saves land in the order requested.
    private val lock = Mutex()

    // Files that are damaged and could not be backed up: never overwrite them.
    private val protectedFiles = mutableSetOf<String>()

    private suspend fun <T> locked(block: () -> T): T =
        lock.withLock { withContext(Dispatchers.IO) { block() } }

    /** Keeps a copy of an unreadable file before anything can overwrite it. */
    private fun preserveDamaged(file: File) {
        try {
            file.copyTo(File(file.parentFile, "${file.name}.damaged-${System.currentTimeMillis()}"))
        } catch (_: Throwable) {
            protectedFiles.add(file.name)
        }
    }

    private fun profileFile(profileId: String): File {
        val safe = profileId.replace(Regex("[^A-Za-z0-9_-]"), "_")
        return File(context.filesDir, "vortex_profile_$safe.json")
    }

    suspend fun loadIndex(): ProfileIndex = locked {
        if (!indexFile.exists()) return@locked ProfileIndex()
        try {
            json.decodeFromString<ProfileIndex>(indexFile.readText(Charsets.UTF_8))
        } catch (_: Throwable) {
            preserveDamaged(indexFile)
            ProfileIndex()
        }
    }

    suspend fun saveIndex(index: ProfileIndex) = locked {
        writeAtomic(indexFile, json.encodeToString(index))
    }

    suspend fun loadProfile(profileId: String, migrateLegacyIfMissing: Boolean): PersistedState = locked {
        val f = profileFile(profileId)
        val source = when {
            f.exists() -> f
            migrateLegacyIfMissing && legacyFile.exists() -> legacyFile
            else -> return@locked PersistedState()
        }
        try {
            val loaded = json.decodeFromString<PersistedState>(source.readText(Charsets.UTF_8))
            if (source == legacyFile) writeAtomic(f, json.encodeToString(loaded))
            loaded
        } catch (_: Throwable) {
            preserveDamaged(source)
            PersistedState()
        }
    }

    suspend fun saveProfile(profileId: String, state: PersistedState) = locked {
        writeAtomic(profileFile(profileId), json.encodeToString(state))
    }

    suspend fun loadResume(): ResumeState? = locked {
        if (!resumeFile.exists()) return@locked null
        try {
            json.decodeFromString<ResumeState>(resumeFile.readText(Charsets.UTF_8))
        } catch (_: Throwable) {
            null
        }
    }

    suspend fun saveResume(state: ResumeState) = locked {
        writeAtomic(resumeFile, json.encodeToString(state))
    }

    suspend fun deleteProfileFile(profileId: String) = locked {
        try {
            profileFile(profileId).delete()
        } catch (_: Throwable) {
        }
        Unit
    }

    private fun writeAtomic(target: File, content: String) {
        if (target.name in protectedFiles) return
        try {
            val tmp = File(target.parentFile, "${target.name}.tmp")
            tmp.writeText(content, Charsets.UTF_8)
            if (!tmp.renameTo(target)) {
                target.writeText(content, Charsets.UTF_8)
                tmp.delete()
            }
        } catch (_: Throwable) {
        }
    }
}
