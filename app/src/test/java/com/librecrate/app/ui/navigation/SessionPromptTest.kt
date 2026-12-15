package com.librecrate.app.ui.navigation

import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * Verifies the unlock prompt is shown whenever the vault session is not usable.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class SessionPromptTest {

    @get:Rule
    val composeTestRule = createComposeRule()

    @Test
    fun `locked session prompts again when it becomes observable`() {
        val locked = mutableStateOf(false)
        val prompts = mutableListOf<String>()
        composeTestRule.setContent {
            PromptForPasswordOnRelock(
                isReady = true,
                sessionLocked = locked.value,
                isPasswordSet = { true },
                hasSessionKey = { true },
                onPrompt = { prompts.add("prompt") },
            )
        }
        composeTestRule.runOnIdle { locked.value = true }
        composeTestRule.waitForIdle()
        // We still want to respect explicit lock state if set; behavior unchanged for the component
        assertEquals(1, prompts.size)
    }

    @Test
    fun `does not prompt while the vault is still unlocked`() {
        val prompts = mutableListOf<String>()
        composeTestRule.setContent {
            PromptForPasswordOnRelock(
                isReady = true,
                sessionLocked = false,
                isPasswordSet = { true },
                hasSessionKey = { true },
                onPrompt = { prompts.add("prompt") },
            )
        }
        composeTestRule.waitForIdle()
        assertEquals(0, prompts.size)
    }

    @Test
    fun `prompts when session key is missing after process death`() {
        val prompts = mutableListOf<String>()
        composeTestRule.setContent {
            PromptForPasswordOnRelock(
                isReady = true,
                sessionLocked = false,
                isPasswordSet = { true },
                hasSessionKey = { false },
                onPrompt = { prompts.add("prompt") },
            )
        }
        composeTestRule.waitForIdle()
        assertEquals(1, prompts.size)
    }

    @Test
    fun `does not prompt on first launch without a password`() {
        val locked = mutableStateOf(false)
        val prompts = mutableListOf<String>()
        composeTestRule.setContent {
            PromptForPasswordOnRelock(
                isReady = true,
                sessionLocked = locked.value,
                isPasswordSet = { false },
                hasSessionKey = { false },
                onPrompt = { prompts.add("prompt") },
            )
        }
        composeTestRule.runOnIdle { locked.value = true }
        composeTestRule.waitForIdle()
        assertEquals(0, prompts.size)
    }

    @Test
    fun `waits for the nav graph before prompting`() {
        val ready = mutableStateOf(false)
        val locked = mutableStateOf(true)
        val prompts = mutableListOf<String>()
        composeTestRule.setContent {
            PromptForPasswordOnRelock(
                isReady = ready.value,
                sessionLocked = locked.value,
                isPasswordSet = { true },
                hasSessionKey = { false },
                onPrompt = { prompts.add("prompt") },
            )
        }
        composeTestRule.waitForIdle()
        assertEquals(0, prompts.size)
        composeTestRule.runOnIdle { ready.value = true }
        composeTestRule.waitForIdle()
        assertEquals(1, prompts.size)
    }
}
