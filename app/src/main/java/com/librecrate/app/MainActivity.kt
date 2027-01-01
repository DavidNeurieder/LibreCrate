package com.librecrate.app
import android.content.Intent
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import android.content.SharedPreferences
import android.net.Uri
import android.os.Bundle
import android.view.MotionEvent
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.Surface
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.onKeyEvent
import androidx.navigation.compose.rememberNavController
import com.librecrate.app.data.AppPreferencesStore
import com.librecrate.app.ui.navigation.LibreCrateNavGraph
import com.librecrate.app.ui.navigation.PromptForPasswordOnRelock
import com.librecrate.app.ui.navigation.Routes
import com.librecrate.app.ui.navigation.SessionRouting


class MainActivity : ComponentActivity() {
    private val pendingImportUris = mutableStateOf<List<Uri>>(emptyList())
    private val pendingSharedText = mutableStateOf<String?>(null)
    private val prefsListener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        if (key == "screenshots_enabled") {
            updateScreenCaptureFlag()
        }
    }
    override fun onCreate(savedInstanceState: Bundle?) {
        installSplashScreen()
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        updateScreenCaptureFlag()
        getSharedPreferences("app_preferences", MODE_PRIVATE)
            .registerOnSharedPreferenceChangeListener(prefsListener)
        handleShareIntent(intent)
        val app = application as LibreCrateApplication
        setContent {
            val colorScheme = if (isSystemInDarkTheme()) darkColorScheme() else lightColorScheme()
            MaterialTheme(colorScheme = colorScheme) {
                Surface(
                    modifier = Modifier.fillMaxSize(),
                    color = MaterialTheme.colorScheme.background,
                ) {
                    val navController = rememberNavController()
                    val startDestination = remember {
                        // File-only check: avoids loading libvault_native.so before first frame.
                        SessionRouting.startDestination(
                            isPasswordSet = com.librecrate.app.data.encryption.EncryptionManager.isPasswordConfigured(app),
                            hasSessionKey = false,
                        )
                    }
                    val sessionLocked by app.sessionLocked.collectAsState()
                    val warningSeconds by if (app.isIdleLockManagerInitialized()) {
                        app.idleLockManager.warningSeconds.collectAsState()
                    } else {
                        remember { mutableStateOf<Long?>(null) }
                    }
                    // The session key lives only in memory. After process death (e.g.
                    // Android profile/user switch) the nav back stack can be restored
                    // to the library while the vault is closed and empty — force unlock.
                    PromptForPasswordOnRelock(
                        isReady = true,
                        sessionLocked = sessionLocked,
                        isPasswordSet = { com.librecrate.app.data.encryption.EncryptionManager.isPasswordConfigured(app) },
                        hasSessionKey = { app.isEncryptionManagerInitialized() && app.encryptionManager.getMasterKeyForSession() != null },
                        onPrompt = {
                            val current = navController.currentBackStackEntry?.destination?.route
                            if (current != Routes.UNLOCK) {
                                navController.navigate(Routes.UNLOCK) {
                                    popUpTo(navController.graph.id) { inclusive = true }
                                    launchSingleTop = true
                                }
                            }
                        },
                    )
                    val remaining = warningSeconds
                    if (!sessionLocked && remaining != null) {
                        AlertDialog(
                            onDismissRequest = { app.idleLockManager.dismissWarning() },
                            title = { Text("Vault will lock soon") },
                            text = { Text("Vault will lock in $remaining seconds.") },
                            confirmButton = {
                                TextButton(onClick = { app.idleLockManager.dismissWarning() }) {
                                    Text("Stay unlocked")
                                }
                            },
                            dismissButton = {
                                TextButton(onClick = { app.lockSession() }) {
                                    Text("Lock now")
                                }
                            },
                        )
                    }
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .onKeyEvent {
                                if (app.isIdleLockManagerInitialized()) app.idleLockManager.recordActivity()
                                false
                            },
                    ) {
                        LibreCrateNavGraph(
                            navController = navController,
                            startDestination = startDestination,
                            onUnlocked = { /* handled in NavGraph */ },
                            pendingImportUris = pendingImportUris.value,
                            pendingSharedText = pendingSharedText.value,
                            onPendingImportConsumed = { pendingImportUris.value = emptyList() },
                            onPendingSharedTextConsumed = { pendingSharedText.value = null },
                            onImportUrisSelected = { pendingImportUris.value = it },
                        )
                    }
                }
            }
        }
    }
    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_DOWN || ev.actionMasked == MotionEvent.ACTION_SCROLL) {
            val app = application as LibreCrateApplication
            if (app.isIdleLockManagerInitialized()) app.idleLockManager.recordActivity()
        }
        return super.dispatchTouchEvent(ev)
    }

    override fun onDestroy() {
        super.onDestroy()
        getSharedPreferences("app_preferences", MODE_PRIVATE)
            .unregisterOnSharedPreferenceChangeListener(prefsListener)
    }
    private fun updateScreenCaptureFlag() {
        if (AppPreferencesStore.isScreenshotsEnabled(this)) {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        } else {
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleShareIntent(intent)
    }
    private fun handleShareIntent(intent: Intent) {
        when (intent.action) {
            Intent.ACTION_SEND -> {
                val sharedText = intent.getStringExtra(Intent.EXTRA_TEXT)?.trim()?.takeIf { it.isNotEmpty() }
                val sharedSubject = intent.getStringExtra(Intent.EXTRA_SUBJECT)?.trim().orEmpty()
                val streamUri = if (android.os.Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java) else @Suppress("DEPRECATION") intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
                if (sharedText != null && intent.type?.startsWith("text/") == true && streamUri == null) {
                    val content = if (sharedSubject.isNotEmpty() && !sharedText.startsWith(sharedSubject)) {
                        "# $sharedSubject\n\n$sharedText"
                    } else {
                        sharedText
                    }
                    pendingSharedText.value = content
                    return
                }
                val uri = if (android.os.Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java) else @Suppress("DEPRECATION") intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
                if (uri != null && uri.scheme == "content") {
                    pendingImportUris.value = listOf(uri)
                }
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                val uris: List<Uri> = if (android.os.Build.VERSION.SDK_INT >= 33) {
                    intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
                        ?: emptyList()
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)
                        ?: emptyList()
                }
                pendingImportUris.value = uris.filter { it.scheme == "content" }
            }
        }
    }
}
