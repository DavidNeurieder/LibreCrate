package com.librecrate.app.ui.navigation

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect

/**
 * Decisions for the unlock/session UI.
 *
 * A session is "unlocked" only when the master key is present in memory.
 * That key is lost on process death (e.g. after switching Android profiles or
 * when the system reclaims the app), so the app must prompt for the password
 * again before showing vault data.
 */
object SessionRouting {

    /** Destination to start the nav graph on. */
    fun startDestination(isPasswordSet: Boolean, hasSessionKey: Boolean): String = when {
        !isPasswordSet -> Routes.PASSWORD_SETUP
        hasSessionKey -> Routes.LIBRARY
        else -> Routes.UNLOCK
    }

    /**
     * Whether the unlock screen must be shown.
     *
     * True when a password is configured but either the session key is missing
     * (process death / fresh start) or the session was explicitly locked.
     */
    fun needsUnlock(isPasswordSet: Boolean, hasSessionKey: Boolean, sessionLocked: Boolean): Boolean =
        isPasswordSet && (!hasSessionKey || sessionLocked)
}

/**
 * Sends the user to the unlock screen when the vault session is not usable.
 */
@Composable
fun PromptForPasswordOnRelock(
    isReady: Boolean,
    sessionLocked: Boolean,
    isPasswordSet: () -> Boolean,
    hasSessionKey: () -> Boolean,
    onPrompt: () -> Unit,
) {
    LaunchedEffect(isReady, sessionLocked) {
        if (isReady && SessionRouting.needsUnlock(isPasswordSet(), hasSessionKey(), sessionLocked)) {
            onPrompt()
        }
    }
}
