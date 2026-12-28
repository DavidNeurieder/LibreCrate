package com.librecrate.app.ui.viewer

import android.app.Activity
import android.os.Build
import android.view.WindowManager
import androidx.compose.foundation.clickable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [26, 34])
class FullscreenWindowTest {

    @get:Rule
    val composeTestRule = createComposeRule()

    @Test
    fun `immersive mode restores cutout mode and leaves window flags untouched`() {
        val window = Robolectric.buildActivity(Activity::class.java).setup().get().window
        val originalFlags = window.attributes.flags
        val originalCutout = if (Build.VERSION.SDK_INT >= 28) {
            window.attributes.layoutInDisplayCutoutMode
        } else 0

        setImmersiveMode(window, true)
        if (Build.VERSION.SDK_INT >= 28) {
            assertEquals(
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_NEVER,
                window.attributes.layoutInDisplayCutoutMode,
            )
            assertNotEquals(originalCutout, window.attributes.layoutInDisplayCutoutMode)
        }
        assertEquals(originalFlags, window.attributes.flags)

        setImmersiveMode(window, false)
        if (Build.VERSION.SDK_INT >= 28) {
            assertEquals(originalCutout, window.attributes.layoutInDisplayCutoutMode)
        }
        assertEquals(originalFlags, window.attributes.flags)
    }

    @Test
    fun `immersive mode hides and restores system ui visibility on legacy APIs`() {
        val window = Robolectric.buildActivity(Activity::class.java).setup().get().window
        val decor = window.decorView
        val original = decor.systemUiVisibility

        setImmersiveMode(window, true)
        if (Build.VERSION.SDK_INT < 30) {
            assertNotEquals(original, decor.systemUiVisibility)
        }

        setImmersiveMode(window, false)
        assertEquals(original, decor.systemUiVisibility)
    }

    @Test
    fun `fullscreen hud shows page label and exit button only when visible`() {
        val hudRef = mutableStateOf<FullscreenHudState?>(null)
        composeTestRule.setContent {
            val hud = rememberFullscreenHudState(enabled = true)
            LaunchedEffect(Unit) { hudRef.value = hud }
            MaterialTheme {
                FullscreenHud(
                    visible = hud.visible,
                    pageLabel = "Page 3 of 10",
                    onExit = {},
                )
            }
        }
        composeTestRule.onNodeWithText("Page 3 of 10").assertExists()
        composeTestRule.onNodeWithContentDescription("Exit fullscreen").assertExists()

        composeTestRule.runOnUiThread { (hudRef.value as? FullscreenHudState)?.hide() }
        composeTestRule.onNodeWithText("Page 3 of 10").assertDoesNotExist()
        composeTestRule.onNodeWithContentDescription("Exit fullscreen").assertDoesNotExist()
    }

    @Test
    fun `hud state tracks enabled and activity`() {
        val state = FullscreenHudState()
        state.onActivity()
        assertFalse(state.visible)

        state.setEnabled(true)
        assertTrue(state.visible)
        val initialTick = state.activityTick
        state.onActivity()
        assertTrue(state.visible)
        assertEquals(initialTick + 1, state.activityTick)

        state.setEnabled(false)
        assertFalse(state.visible)
        state.onActivity()
        assertFalse(state.visible)
    }

    @Test
    fun `fullscreen hud auto hides and reappears on activity`() {
        var hudRef by mutableStateOf<FullscreenHudState?>(null)
        composeTestRule.mainClock.autoAdvance = false
        composeTestRule.setContent {
            val hud = rememberFullscreenHudState(enabled = true)
            LaunchedEffect(Unit) { hudRef = hud }
            MaterialTheme {
                Text("Activity", modifier = Modifier.clickable { hud.onActivity() })
                FullscreenHud(
                    visible = hud.visible,
                    pageLabel = "Page 1 of 5",
                    onExit = {},
                )
            }
        }
        composeTestRule.mainClock.advanceTimeByFrame()
        composeTestRule.onNodeWithText("Page 1 of 5").assertExists()

        composeTestRule.mainClock.advanceTimeBy(FULLSCREEN_HUD_TIMEOUT_MS + 100)
        composeTestRule.onNodeWithText("Page 1 of 5").assertDoesNotExist()

        composeTestRule.onNodeWithText("Activity").performClick()
        composeTestRule.mainClock.advanceTimeBy(100)
        composeTestRule.onNodeWithText("Page 1 of 5").assertExists()
    }
}
