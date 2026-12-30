package com.vortex.music.data

import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import com.vortex.music.BuildConfig

/**
 * Instant Firebase Cloud Messaging receiver for Vortex releases.
 * Receives high-priority data pushes sent automatically by GitHub Actions on every release,
 * checks semver against the installed version, and pops a single native Android notification
 * even when Vortex Mobile is completely closed.
 */
class VortexMessagingService : FirebaseMessagingService() {

    companion object {
        const val TOPIC_UPDATES = "vortex_updates"

        fun subscribeToUpdates() {
            try {
                FirebaseMessaging.getInstance().subscribeToTopic(TOPIC_UPDATES)
            } catch (_: Throwable) {
            }
        }
    }

    override fun onNewToken(token: String) {
        super.onNewToken(token)
        subscribeToUpdates()
    }

    override fun onMessageReceived(message: RemoteMessage) {
        super.onMessageReceived(message)
        val remoteVer = message.data["version"]?.trim()?.removePrefix("v")?.removePrefix("V")
        if (remoteVer.isNullOrBlank() || !Regex("""^\d+\.\d+\.\d+$""").matches(remoteVer)) return
        if (!AppUpdater.isNewer(remoteVer, BuildConfig.VERSION_NAME)) return

        val rawUrl = message.data["download_url"].orEmpty().trim()
        val safeUrl = if (AppUpdater.isTrustedDownloadUrl(rawUrl)) rawUrl else ""
        val notes = message.data["notes"].orEmpty().take(300)
        AppUpdater().showUpdateNotification(
            applicationContext,
            UpdateRelease(
                version = remoteVer,
                downloadUrl = safeUrl,
                notes = notes,
            ),
        )
    }
}
