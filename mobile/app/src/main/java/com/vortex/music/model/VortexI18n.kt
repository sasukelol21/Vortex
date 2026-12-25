package com.vortex.music.model

object VortexI18n {
    @Volatile
    var current: AppLanguage = AppLanguage.Es

    fun t(es: String, en: String): String = if (current == AppLanguage.En) en else es
}
