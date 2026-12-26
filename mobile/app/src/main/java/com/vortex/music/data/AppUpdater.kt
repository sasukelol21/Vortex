package com.vortex.music.data

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import com.vortex.music.MainActivity
import com.vortex.music.R
import com.vortex.music.model.VortexI18n
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.TimeUnit

data class UpdateRelease(
    val version: String,
    val downloadUrl: String,
    val notes: String,
)

class AppUpdater {
    companion object {
        private const val LATEST_RELEASE_API =
            "https://api.github.com/repos/sasukelol21/Vortex/releases/latest"
        const val EXTRA_OPEN_UPDATES = "vortex_open_updates"
        private const val CHANNEL_UPDATES = "vortex_updates"
        private const val NOTIF_UPDATE_ID = 4201
        private const val PREFS_UPDATES = "vortex_updates_prefs"
        private const val KEY_LAST_NOTIFIED = "last_notified_version"

        fun parseSemver(raw: String): Triple<Int, Int, Int> {
            val clean = raw.trim().removePrefix("v").removePrefix("V")
                .substringBefore('-').substringBefore('+')
            val parts = clean.split('.')
            val major = parts.getOrNull(0)?.toIntOrNull() ?: 0
            val minor = parts.getOrNull(1)?.toIntOrNull() ?: 0
            val patch = parts.getOrNull(2)?.toIntOrNull() ?: 0
            return Triple(major, minor, patch)
        }

        fun isNewer(remote: String, current: String): Boolean {
            val r = parseSemver(remote)
            val c = parseSemver(current)
            if (r.first != c.first) return r.first > c.first
            if (r.second != c.second) return r.second > c.second
            return r.third > c.third
        }
    }

    private val http = OkHttpClient.Builder()
        .connectTimeout(15, TimeUnit.SECONDS)
        .readTimeout(60, TimeUnit.SECONDS)
        .followRedirects(true)
        .build()

    private val json = Json { ignoreUnknownKeys = true }

    suspend fun checkForUpdate(currentVersion: String): Result<UpdateRelease?> = withContext(Dispatchers.IO) {
        try {
            val req = Request.Builder()
                .url(LATEST_RELEASE_API)
                .header("Accept", "application/vnd.github+json")
                .header("User-Agent", "Vortex-Mobile/$currentVersion")
                .get()
                .build()
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    return@withContext Result.failure(IllegalStateException("HTTP ${resp.code}"))
                }
                val body = resp.body?.string().orEmpty()
                val root = json.parseToJsonElement(body).jsonObject
                val tag = root["tag_name"]?.jsonPrimitive?.content?.trim()?.removePrefix("v")?.removePrefix("V")
                    ?: return@withContext Result.success(null)
                if (!isNewer(tag, currentVersion)) {
                    return@withContext Result.success(null)
                }
                val assets = root["assets"]?.jsonArray
                var apkUrl: String? = null
                var apkVersion: String? = null
                val verRegex = Regex("""(\d+\.\d+\.\d+)""")
                if (assets != null) {
                    for (el in assets) {
                        val obj = el.jsonObject
                        val name = obj["name"]?.jsonPrimitive?.content.orEmpty()
                        val url = obj["browser_download_url"]?.jsonPrimitive?.content.orEmpty()
                        if (name.lowercase().endsWith(".apk") && url.startsWith("https://")) {
                            apkUrl = url
                            apkVersion = verRegex.find(name)?.groupValues?.getOrNull(1)
                            break
                        }
                    }
                }
                if (apkUrl.isNullOrBlank()) {
                    return@withContext Result.success(null)
                }
                val effectiveVersion = apkVersion ?: tag
                if (!isNewer(effectiveVersion, currentVersion)) {
                    return@withContext Result.success(null)
                }
                val notes = root["body"]?.jsonPrimitive?.content.orEmpty()
                    .lines()
                    .map { it.trim() }
                    .filter { it.isNotEmpty() }
                    .take(4)
                    .joinToString("\n")
                Result.success(UpdateRelease(version = effectiveVersion, downloadUrl = apkUrl, notes = notes))
            }
        } catch (t: Throwable) {
            Result.failure(t)
        }
    }

    fun showUpdateNotification(context: Context, release: UpdateRelease) {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                val granted = ContextCompat.checkSelfPermission(
                    context,
                    Manifest.permission.POST_NOTIFICATIONS,
                ) == PackageManager.PERMISSION_GRANTED
                if (!granted) return
            }

            val prefs = context.getSharedPreferences(PREFS_UPDATES, Context.MODE_PRIVATE)
            if (prefs.getString(KEY_LAST_NOTIFIED, null) == release.version) {
                return
            }

            val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && nm != null) {
                val ch = NotificationChannel(
                    CHANNEL_UPDATES,
                    VortexI18n.t("Actualizaciones de Vortex", "Vortex Updates"),
                    NotificationManager.IMPORTANCE_DEFAULT,
                ).apply {
                    description = VortexI18n.t(
                        "Avisos cuando hay una nueva versión de Vortex disponible",
                        "Alerts when a new version of Vortex is available",
                    )
                }
                nm.createNotificationChannel(ch)
            }

            val tapIntent = Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                putExtra(EXTRA_OPEN_UPDATES, true)
            }
            val pi = PendingIntent.getActivity(
                context,
                NOTIF_UPDATE_ID,
                tapIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )

            val title = VortexI18n.t(
                "Nueva actualización de Vortex (v${release.version})",
                "New Vortex update available (v${release.version})",
            )
            val body = VortexI18n.t(
                "Toca para abrir Ajustes e instalar la nueva versión.",
                "Tap to open Settings and install the new version.",
            )

            val notif = NotificationCompat.Builder(context, CHANNEL_UPDATES)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(NotificationCompat.BigTextStyle().bigText(body))
                .setPriority(NotificationCompat.PRIORITY_DEFAULT)
                .setAutoCancel(true)
                .setContentIntent(pi)
                .build()

            NotificationManagerCompat.from(context).notify(NOTIF_UPDATE_ID, notif)
            prefs.edit().putString(KEY_LAST_NOTIFIED, release.version).apply()
        } catch (_: Throwable) {
        }
    }

    suspend fun downloadAndInstallApk(
        context: Context,
        downloadUrl: String,
        currentVersion: String,
        onProgress: (Int) -> Unit,
    ): Result<Unit> = withContext(Dispatchers.IO) {
        try {
            val req = Request.Builder()
                .url(downloadUrl)
                .header("User-Agent", "Vortex-Mobile/$currentVersion")
                .get()
                .build()
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    return@withContext Result.failure(IllegalStateException("HTTP ${resp.code}"))
                }
                val body = resp.body ?: return@withContext Result.failure(IllegalStateException("Empty body"))
                val totalBytes = body.contentLength()
                val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
                val apkFile = File(updatesDir, "vortex-update.apk")
                if (apkFile.exists()) apkFile.delete()

                var copied = 0L
                var lastPct = -1
                body.byteStream().use { input ->
                    FileOutputStream(apkFile).use { output ->
                        val buf = ByteArray(16 * 1024)
                        while (true) {
                            val read = input.read(buf)
                            if (read <= 0) break
                            output.write(buf, 0, read)
                            copied += read
                            if (totalBytes > 0L) {
                                val pct = ((copied * 100L) / totalBytes).toInt().coerceIn(0, 100)
                                if (pct != lastPct) {
                                    lastPct = pct
                                    onProgress(pct)
                                }
                            }
                        }
                    }
                }

                // Sanity check: APK must be a valid ZIP archive > 1 MB
                if (apkFile.length() < 1_000_000L) {
                    apkFile.delete()
                    return@withContext Result.failure(IllegalStateException("Invalid APK size"))
                }
                val header = ByteArray(2)
                apkFile.inputStream().use { it.read(header) }
                if (header[0] != 0x50.toByte() || header[1] != 0x4B.toByte()) {
                    apkFile.delete()
                    return@withContext Result.failure(IllegalStateException("Invalid APK file"))
                }
                onProgress(100)

                val uri = FileProvider.getUriForFile(
                    context,
                    "${context.packageName}.fileprovider",
                    apkFile,
                )
                val installIntent = Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(uri, "application/vnd.android.package-archive")
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                withContext(Dispatchers.Main) {
                    context.startActivity(installIntent)
                }
                Result.success(Unit)
            }
        } catch (t: Throwable) {
            Result.failure(t)
        }
    }
}
