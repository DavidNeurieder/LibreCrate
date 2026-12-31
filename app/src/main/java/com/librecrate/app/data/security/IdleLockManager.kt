package com.librecrate.app.data.security

import android.app.Application
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner
import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.SecuritySettings
import com.librecrate.app.data.SecuritySettingsStore
import com.librecrate.app.util.ErrorLogger
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.vault_native.IdleLockActionKind
import uniffi.vault_native.IdleLockPolicy

/**
 * Android adapter for the shared Rust idle-lock policy.
 *
 * Activity/lifecycle signals are reported here; the Rust core decides when to lock.
 * Timers are driven on the main thread; locking itself runs via [onLock].
 */
class IdleLockManager(
    private val app: Application,
    private val onLock: (String?) -> Unit,
) : DefaultLifecycleObserver {
    private var settings: SecuritySettings = SecuritySettingsStore.load(app)
    private var policy: IdleLockPolicy = newPolicy()
    private val handler = Handler(Looper.getMainLooper())
    private var running = false
    private var foreground = false
    private val _warningSeconds = MutableStateFlow<Long?>(null)
    val warningSeconds: StateFlow<Long?> = _warningSeconds.asStateFlow()

    private val tick = object : Runnable {
        override fun run() {
            if (!running) return
            try {
                handle(policy.evaluate(nowMs().toULong()))
            } catch (e: Exception) {
                ErrorLogger.logException(app, TAG, "idle lock tick failed", e)
            }
            handler.postDelayed(this, TICK_INTERVAL_MS)
        }
    }

    private val screenReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (!running) return
            when (intent.action) {
                Intent.ACTION_SCREEN_OFF -> handle(policy.setScreenOn(false, nowMs().toULong()))
                Intent.ACTION_SCREEN_ON -> handle(policy.setScreenOn(true, nowMs().toULong()))
            }
        }
    }

    fun start() {
        if (running) return
        running = true
        val filter = IntentFilter().apply {
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(Intent.ACTION_SCREEN_ON)
        }
        app.registerReceiver(screenReceiver, filter)
        ProcessLifecycleOwner.get().lifecycle.addObserver(this)
        policy.setForeground(false, nowMs().toULong())
    }

    fun stop() {
        running = false
        handler.removeCallbacks(tick)
        app.unregisterReceiver(screenReceiver)
        ProcessLifecycleOwner.get().lifecycle.removeObserver(this)
    }

    override fun onStart(owner: LifecycleOwner) {
        foreground = true
        if (sessionUnlocked()) resume()
    }

    override fun onStop(owner: LifecycleOwner) {
        foreground = false
        handler.removeCallbacks(tick)
        handle(policy.setForeground(false, nowMs().toULong()))
    }

    /** Call after a successful unlock. */
    fun onUnlock() {
        policy = newPolicy()
        policy.markUnlocked(nowMs().toULong())
        if (foreground) resume()
    }

    /** Call when the session is locked or key material is cleared. */
    fun onLockComplete() {
        handler.removeCallbacks(tick)
        policy.manualLock(nowMs().toULong())
    }

    fun applySettings(newSettings: SecuritySettings) {
        settings = newSettings.normalized()
        SecuritySettingsStore.save(app, settings)
        if (sessionUnlocked()) {
            handle(
                policy.setConfig(
                    settings.timeoutSeconds()?.toULong(),
                    settings.lockOnSuspend,
                    settings.pauseWhileReading,
                    nowMs().toULong(),
                ),
            )
            if (foreground) {
                handler.removeCallbacks(tick)
                handler.postDelayed(tick, TICK_INTERVAL_MS)
            }
        }
    }

    fun currentSettings(): SecuritySettings = settings

    /** Real user input only (touch/key/scroll/page change), not recomposition. */
    fun recordActivity(isReading: Boolean = false) {
        if (!running || !sessionUnlocked()) return
        if (isReading && !settings.pauseWhileReading) return
        handle(policy.recordActivity(nowMs().toULong()))
    }

    fun setReading(active: Boolean) {
        if (!running || !sessionUnlocked()) return
        handle(policy.setReading(active, nowMs().toULong()))
    }

    fun lockNow() {
        if (!running || !sessionUnlocked()) return
        handle(policy.manualLock(nowMs().toULong()))
    }

    fun dismissWarning() {
        _warningSeconds.value = null
        recordActivity()
    }

    private fun resume() {
        handler.removeCallbacks(tick)
        handle(policy.setForeground(true, nowMs().toULong()))
        handler.postDelayed(tick, TICK_INTERVAL_MS)
    }

    private fun newPolicy(): IdleLockPolicy = IdleLockPolicy(
        timeoutSeconds = settings.timeoutSeconds()?.toULong(),
        lockOnSuspend = settings.lockOnSuspend,
        pauseWhileReading = settings.pauseWhileReading,
        nowMs = nowMs().toULong(),
    )

    private fun handle(decision: uniffi.vault_native.IdleLockDecision) {
        when (decision.action) {
            IdleLockActionKind.SHOW_WARNING -> {
                _warningSeconds.value = decision.secondsRemaining?.toLong()
            }
            IdleLockActionKind.NONE,
            IdleLockActionKind.HIDE_WARNING -> {
                _warningSeconds.value = null
            }
            IdleLockActionKind.LOCK_NOW -> {
                _warningSeconds.value = null
                handler.removeCallbacks(tick)
                onLock(decision.reason)
            }
        }
    }

    private fun nowMs(): Long = SystemClock.elapsedRealtime()

    private fun sessionUnlocked(): Boolean {
        val application = app as LibreCrateApplication
        return application.encryptionManager.getMasterKeyForSession() != null &&
            !application.sessionLocked.value
    }

    companion object {
        private const val TAG = "IdleLockManager"
        private const val TICK_INTERVAL_MS = 10_000L
    }
}
