package com.vortex.music.data

import android.content.Context
import com.vortex.music.model.PersistedState
import com.vortex.music.model.ProfileIndex
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File

class VortexStore(private val context: Context) {
    private val legacyFile = File(context.filesDir, "vortex_mobile_state.json")
    private val indexFile = File(context.filesDir, "vortex_profiles.json")
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        prettyPrint = false
    }

    private fun profileFile(profileId: String): File {
        val safe = profileId.replace(Regex("[^A-Za-z0-9_-]"), "_")
        return File(context.filesDir, "vortex_profile_$safe.json")
    }

    suspend fun loadIndex(): ProfileIndex = withContext(Dispatchers.IO) {
        try {
            if (!indexFile.exists()) return@withContext ProfileIndex()
            json.decodeFromString<ProfileIndex>(indexFile.readText(Charsets.UTF_8))
        } catch (_: Throwable) {
            ProfileIndex()
        }
    }

    suspend fun saveIndex(index: ProfileIndex) = withContext(Dispatchers.IO) {
        writeAtomic(indexFile, json.encodeToString(index))
    }

    suspend fun loadProfile(profileId: String, migrateLegacyIfMissing: Boolean): PersistedState =
        withContext(Dispatchers.IO) {
            try {
                val f = profileFile(profileId)
                if (f.exists()) {
                    return@withContext json.decodeFromString<PersistedState>(f.readText(Charsets.UTF_8))
                }
                if (migrateLegacyIfMissing && legacyFile.exists()) {
                    val migrated = json.decodeFromString<PersistedState>(legacyFile.readText(Charsets.UTF_8))
                    writeAtomic(f, json.encodeToString(migrated))
                    return@withContext migrated
                }
                PersistedState()
            } catch (_: Throwable) {
                PersistedState()
            }
        }

    suspend fun saveProfile(profileId: String, state: PersistedState) = withContext(Dispatchers.IO) {
        writeAtomic(profileFile(profileId), json.encodeToString(state))
    }

    suspend fun deleteProfileFile(profileId: String) = withContext(Dispatchers.IO) {
        try {
            profileFile(profileId).delete()
        } catch (_: Throwable) {
        }
    }

    private fun writeAtomic(target: File, content: String) {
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
