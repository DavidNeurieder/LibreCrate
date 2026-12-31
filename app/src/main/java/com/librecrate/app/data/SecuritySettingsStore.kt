package com.librecrate.app.data

import android.content.Context

data class SecuritySettings(
    val autoLockEnabled: Boolean = true,
    val timeoutMinutes: Int = 15,
    val pauseWhileReading: Boolean = true,
    val lockOnSuspend: Boolean = false,
) {
    val allowedTimeouts: List<Int> = listOf(5, 10, 15, 30, 60)

    fun normalized(): SecuritySettings = copy(
        timeoutMinutes = if (timeoutMinutes in allowedTimeouts) timeoutMinutes else 15,
    )

    fun timeoutSeconds(): Long? =
        if (autoLockEnabled) normalized().timeoutMinutes * 60L else null
}

object SecuritySettingsStore {
    private const val PREFS_NAME = "security_settings"
    private const val KEY_AUTO_LOCK_ENABLED = "auto_lock_enabled"
    private const val KEY_TIMEOUT_MINUTES = "timeout_minutes"
    private const val KEY_PAUSE_WHILE_READING = "pause_while_reading"
    private const val KEY_LOCK_ON_SUSPEND = "lock_on_suspend"

    fun load(context: Context): SecuritySettings {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return SecuritySettings(
            autoLockEnabled = prefs.getBoolean(KEY_AUTO_LOCK_ENABLED, true),
            timeoutMinutes = prefs.getInt(KEY_TIMEOUT_MINUTES, 15),
            pauseWhileReading = prefs.getBoolean(KEY_PAUSE_WHILE_READING, true),
            lockOnSuspend = prefs.getBoolean(KEY_LOCK_ON_SUSPEND, false),
        ).normalized()
    }

    fun save(context: Context, settings: SecuritySettings) {
        val s = settings.normalized()
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putBoolean(KEY_AUTO_LOCK_ENABLED, s.autoLockEnabled)
            .putInt(KEY_TIMEOUT_MINUTES, s.timeoutMinutes)
            .putBoolean(KEY_PAUSE_WHILE_READING, s.pauseWhileReading)
            .putBoolean(KEY_LOCK_ON_SUSPEND, s.lockOnSuspend)
            .apply()
    }
}
