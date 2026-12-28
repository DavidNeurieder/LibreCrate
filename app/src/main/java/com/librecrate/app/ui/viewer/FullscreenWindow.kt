package com.librecrate.app.ui.viewer

import android.app.Activity
import android.os.Build
import android.view.Window
import android.view.WindowManager
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import kotlinx.coroutines.delay

const val FULLSCREEN_HUD_TIMEOUT_MS = 2_500L

private val previousCutoutModes = java.util.WeakHashMap<Window, Int>()

/**
 * Hides or restores the system bars for immersive document reading.
 *
 * Does not touch [WindowManager.LayoutParams.FLAG_SECURE], which is controlled
 * separately by the screenshot preference in each activity.
 */
fun setImmersiveMode(window: Window, enabled: Boolean) {
    val controller = WindowInsetsControllerCompat(window, window.decorView)
    if (enabled) {
        controller.hide(WindowInsetsCompat.Type.systemBars())
        // On API 26-29 BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE sets the sticky
        // immersive flag; clear it so bars stay visible after exiting.
        if (Build.VERSION.SDK_INT < 30) {
            @Suppress("WrongConstant") // lint's androidx model predates BEHAVIOR_SHOW_BARS_BY_TOUCH
            controller.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_BARS_BY_TOUCH
        } else {
            controller.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            previousCutoutModes.putIfAbsent(
                window,
                window.attributes.layoutInDisplayCutoutMode,
            )
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_NEVER
            }
        }
    } else {
        controller.show(WindowInsetsCompat.Type.systemBars())
        // On API 26-29 BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE sets the sticky
        // immersive flag; clear it so bars stay visible after exiting.
        if (Build.VERSION.SDK_INT < 30) {
            @Suppress("WrongConstant") // lint's androidx model predates BEHAVIOR_SHOW_BARS_BY_TOUCH
            controller.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_BARS_BY_TOUCH
        } else {
            controller.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val restored = previousCutoutModes.remove(window)
                ?: WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_DEFAULT
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode = restored
            }
        }
    }
}

/** Applies [setImmersiveMode] while [enabled] and always restores bars on disposal. */
@Composable
fun ImmersiveWindowEffect(enabled: Boolean) {
    val window = (LocalContext.current as? Activity)?.window
    LaunchedEffect(window, enabled) {
        if (window != null) setImmersiveMode(window, enabled)
    }
    DisposableEffect(window) {
        onDispose {
            if (window != null) setImmersiveMode(window, false)
        }
    }
}

class FullscreenHudState(private var enabled: Boolean = false) {
    var visible by mutableStateOf(false)
        private set
    var activityTick by mutableIntStateOf(0)
        private set

    fun setEnabled(enabled: Boolean) {
        this.enabled = enabled
        if (enabled) show() else hide()
    }

    fun show() {
        visible = true
        activityTick++
    }

    fun hide() {
        visible = false
    }

    /** Re-shows the HUD and restarts the auto-hide timer on user activity. */
    fun onActivity() {
        if (!enabled) return
        visible = true
        activityTick++
    }
}

@Composable
fun rememberFullscreenHudState(enabled: Boolean): FullscreenHudState {
    val state = remember { FullscreenHudState(enabled) }
    LaunchedEffect(enabled) {
        state.setEnabled(enabled)
    }
    LaunchedEffect(enabled, state.visible, state.activityTick) {
        if (!enabled || !state.visible) return@LaunchedEffect
        delay(FULLSCREEN_HUD_TIMEOUT_MS)
        state.hide()
    }
    return state
}

/** Compact overlay shown in fullscreen reading mode; renders nothing when hidden. */
@Composable
fun FullscreenHud(
    visible: Boolean,
    pageLabel: String?,
    onExit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (!visible) return
    val scrim = Color(0x99000000)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .safeDrawingPadding()
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.End,
    ) {
        if (pageLabel != null) {
            Text(
                text = pageLabel,
                style = MaterialTheme.typography.labelMedium,
                color = Color.White,
                modifier = Modifier
                    .background(scrim, RoundedCornerShape(20.dp))
                    .padding(horizontal = 12.dp, vertical = 8.dp),
            )
        }
        Spacer(Modifier.weight(1f))
        IconButton(
            onClick = onExit,
            modifier = Modifier
                .background(scrim, RoundedCornerShape(24.dp))
                .size(48.dp),
        ) {
            Icon(
                imageVector = Icons.Filled.FullscreenExit,
                contentDescription = "Exit fullscreen",
                tint = Color.White,
            )
        }
    }
}
