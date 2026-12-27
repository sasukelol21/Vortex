package com.vortex.music.data

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import com.vortex.music.BuildConfig
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * Periodic background JobService that checks GitHub Releases every ~6 hours
 * (only when network is available, surviving device reboots) and delivers a single
 * native Android notification even when Vortex Mobile is completely closed.
 */
class UpdateCheckJobService : JobService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var activeJob: Job? = null

    companion object {
        private const val JOB_ID = 4207
        private const val INTERVAL_MS = 6L * 60L * 60L * 1000L // 6 hours

        fun schedule(context: Context) {
            try {
                val scheduler = context.getSystemService(Context.JOB_SCHEDULER_SERVICE) as? JobScheduler ?: return
                if (scheduler.getPendingJob(JOB_ID) != null) return
                val info = JobInfo.Builder(
                    JOB_ID,
                    ComponentName(context, UpdateCheckJobService::class.java),
                )
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                    .setPeriodic(INTERVAL_MS)
                    .setPersisted(true)
                    .build()
                scheduler.schedule(info)
            } catch (_: Throwable) {
            }
        }
    }

    override fun onStartJob(params: JobParameters?): Boolean {
        activeJob?.cancel()
        activeJob = scope.launch {
            try {
                val updater = AppUpdater()
                val res = updater.checkForUpdate(BuildConfig.VERSION_NAME)
                val release = res.getOrNull()
                if (release != null) {
                    updater.showUpdateNotification(applicationContext, release)
                }
            } catch (_: Throwable) {
            } finally {
                jobFinished(params, false)
            }
        }
        return true
    }

    override fun onStopJob(params: JobParameters?): Boolean {
        activeJob?.cancel()
        return true
    }
}
