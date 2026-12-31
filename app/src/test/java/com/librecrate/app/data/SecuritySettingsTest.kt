package com.librecrate.app.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SecuritySettingsTest {
    @Test
    fun defaults_match_desktop_policy() {
        val settings = SecuritySettings()
        assertEquals(true, settings.autoLockEnabled)
        assertEquals(15, settings.timeoutMinutes)
        assertEquals(true, settings.pauseWhileReading)
        assertEquals(false, settings.lockOnSuspend)
        assertEquals(900L, settings.timeoutSeconds())
    }

    @Test
    fun invalid_timeout_falls_back_to_default() {
        val settings = SecuritySettings(timeoutMinutes = 7).normalized()
        assertEquals(15, settings.timeoutMinutes)
    }

    @Test
    fun disabled_auto_lock_has_no_timeout() {
        val settings = SecuritySettings(autoLockEnabled = false)
        assertNull(settings.timeoutSeconds())
    }

    @Test
    fun all_allowed_timeouts_convert_to_seconds() {
        for (minutes in SecuritySettings().allowedTimeouts) {
            assertEquals(minutes * 60L, SecuritySettings(timeoutMinutes = minutes).timeoutSeconds())
        }
    }
}
