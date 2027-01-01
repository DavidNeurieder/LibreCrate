package com.librecrate.app

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class LibreCrateApplicationTest {

    private fun app(): LibreCrateApplication =
        RuntimeEnvironment.getApplication() as LibreCrateApplication

    @Test
    fun `a fresh session is not locked`() {
        assertFalse(app().sessionLocked.value)
    }

    @Test
    fun `lockSession marks the session locked`() {
        val app = app()
        app.lockSession()
        assertTrue(app.sessionLocked.value)
    }

    @Test
    fun `openVault without a session key fails and stays locked`() {
        val app = app()
        app.lockSession()
        val opened = runBlocking {
            try {
                app.openVault()
            } catch (_: UnsatisfiedLinkError) {
                // Native vault lib unavailable in Robolectric; lock state is still the contract.
                false
            } catch (_: NoClassDefFoundError) {
                false
            }
        }
        assertFalse(opened)
        assertTrue(app.sessionLocked.value)
    }
}
