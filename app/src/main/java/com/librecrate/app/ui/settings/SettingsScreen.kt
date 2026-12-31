package com.librecrate.app.ui.settings
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.width
import androidx.lifecycle.viewmodel.compose.viewModel
import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.AppPreferencesStore
import com.librecrate.app.data.SecuritySettings
import com.librecrate.app.domain.BackupProgress
import com.librecrate.app.util.ErrorLogger
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale


@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(
    onBack: () -> Unit,
    onNavigateToExport: () -> Unit = {},
    viewModel: SettingsViewModel = viewModel(),
) {
    val currentPassword by viewModel.currentPassword.collectAsState()
    val newPassword by viewModel.newPassword.collectAsState()
    val confirmPassword by viewModel.confirmPassword.collectAsState()
    val message by viewModel.message.collectAsState()
    val exportVaultPassword by viewModel.exportVaultPassword.collectAsState()
    val importVaultPassword by viewModel.importVaultPassword.collectAsState()
    val showExportPasswordDialog by viewModel.showExportPasswordDialog.collectAsState()
    val showImportPasswordDialog by viewModel.showImportPasswordDialog.collectAsState()
    val backupProgress by viewModel.backupProgress.collectAsState()
    val isBackupInProgress = backupProgress != null
    val context = LocalContext.current
    val snackbarHostState = remember { SnackbarHostState() }
    var screenshotsEnabled by remember { mutableStateOf(AppPreferencesStore.isScreenshotsEnabled(context)) }
    val app = context.applicationContext as? LibreCrateApplication
    var securitySettings by remember {
        mutableStateOf(app?.idleLockManager?.currentSettings() ?: com.librecrate.app.data.SecuritySettingsStore.load(context))
    }
    var showTimeoutPicker by remember { mutableStateOf(false) }
    val exportLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream"),
    ) { uri ->
        uri?.let { viewModel.onExportConfirmed(it) }
    }
    val importLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri ->
        uri?.let {
            viewModel.pendingImportUri.value = it
            viewModel.showImportPasswordDialog.value = true
        }
    }
    LaunchedEffect(message) {
        message?.let {
            snackbarHostState.showSnackbar(it)
            viewModel.clearMessage()
        }
    }
    // Export password dialog
    if (showExportPasswordDialog) {
        var exportPasswordVisible by remember { mutableStateOf(false) }
        AlertDialog(
            onDismissRequest = { viewModel.cancelExport() },
            title = { Text("Encrypt Backup") },
            text = {
                Column {
                    Text(
                        text = "Enter your vault password to encrypt this backup.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(modifier = Modifier.height(12.dp))
                    OutlinedTextField(
                        value = exportVaultPassword,
                        onValueChange = { viewModel.exportVaultPassword.value = it },
                        label = { Text("Vault password") },
                        singleLine = true,
                        visualTransformation = if (exportPasswordVisible) VisualTransformation.None else PasswordVisualTransformation(),
                        trailingIcon = {
                            IconButton(onClick = { exportPasswordVisible = !exportPasswordVisible }) {
                                Icon(
                                    imageVector = if (exportPasswordVisible) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                                    contentDescription = if (exportPasswordVisible) "Hide" else "Show",
                                )
                            }
                        },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                Button(onClick = {
                    val dateStr = SimpleDateFormat("yyyyMMdd", Locale.US).format(Date())
                    exportLauncher.launch("LibreCrate-$dateStr.librecrate-backup")
                }) {
                    Text("Export")
                }
            },
            dismissButton = {
                TextButton(onClick = { viewModel.cancelExport() }) {
                    Text("Cancel")
                }
            },
        )
    }
    // Import password dialog
    if (showImportPasswordDialog) {
        var importPasswordVisible by remember { mutableStateOf(false) }
        AlertDialog(
            onDismissRequest = { viewModel.cancelImport() },
            title = { Text("Decrypt Backup") },
            text = {
                Column {
                    Text(
                        text = "The passkey of the vault that created this backup is needed to decrypt it. Documents are merged into your current library.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(modifier = Modifier.height(12.dp))
                    OutlinedTextField(
                        value = importVaultPassword,
                        onValueChange = { viewModel.importVaultPassword.value = it },
                        label = { Text("Vault password") },
                        singleLine = true,
                        visualTransformation = if (importPasswordVisible) VisualTransformation.None else PasswordVisualTransformation(),
                        trailingIcon = {
                            IconButton(onClick = { importPasswordVisible = !importPasswordVisible }) {
                                Icon(
                                    imageVector = if (importPasswordVisible) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                                    contentDescription = if (importPasswordVisible) "Hide" else "Show",
                                )
                            }
                        },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                Button(onClick = { viewModel.onImportConfirmed() }) {
                    Text("Import")
                }
            },
            dismissButton = {
                TextButton(onClick = { viewModel.cancelImport() }) {
                    Text("Cancel")
                }
            },
        )
    }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Settings") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = "Back",
                        )
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.surface,
                ),
            )
        },
        snackbarHost = { SnackbarHost(snackbarHostState) },
    ) { paddingValues ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(paddingValues)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
        ) {
            SectionHeader("Security")
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.3f),
                ),
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    if (!viewModel.isPasswordSet) {
                        Text(
                            text = "Set Password",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Medium,
                        )
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = "Encrypt your vault with a password",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(modifier = Modifier.height(12.dp))
                        var newPasswordVisible by remember { mutableStateOf(false) }
                        OutlinedTextField(
                            value = newPassword,
                            onValueChange = { viewModel.newPassword.value = it },
                            label = { Text("New password") },
                            singleLine = true,
                            visualTransformation = if (newPasswordVisible) VisualTransformation.None else PasswordVisualTransformation(),
                            trailingIcon = {
                                IconButton(onClick = { newPasswordVisible = !newPasswordVisible }) {
                                    Icon(
                                        imageVector = if (newPasswordVisible) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                                        contentDescription = if (newPasswordVisible) "Hide password" else "Show password",
                                    )
                                }
                            },
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(modifier = Modifier.height(8.dp))
                        var confirmPasswordVisible by remember { mutableStateOf(false) }
                        OutlinedTextField(
                            value = confirmPassword,
                            onValueChange = { viewModel.confirmPassword.value = it },
                            label = { Text("Confirm password") },
                            singleLine = true,
                            visualTransformation = if (confirmPasswordVisible) VisualTransformation.None else PasswordVisualTransformation(),
                            trailingIcon = {
                                IconButton(onClick = { confirmPasswordVisible = !confirmPasswordVisible }) {
                                    Icon(
                                        imageVector = if (confirmPasswordVisible) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                                        contentDescription = if (confirmPasswordVisible) "Hide password" else "Show password",
                                    )
                                }
                            },
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(modifier = Modifier.height(12.dp))
                        Button(
                            onClick = { viewModel.setPassword() },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Set Password")
                        }
                    } else {
                        Text(
                            text = "Change Password",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Medium,
                        )
                        Spacer(modifier = Modifier.height(12.dp))
                        var currentPasswordVisible by remember { mutableStateOf(false) }
                        OutlinedTextField(
                            value = currentPassword,
                            onValueChange = { viewModel.currentPassword.value = it },
                            label = { Text("Current password") },
                            singleLine = true,
                            visualTransformation = if (currentPasswordVisible) VisualTransformation.None else PasswordVisualTransformation(),
                            trailingIcon = {
                                IconButton(onClick = { currentPasswordVisible = !currentPasswordVisible }) {
                                    Icon(
                                        imageVector = if (currentPasswordVisible) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                                        contentDescription = if (currentPasswordVisible) "Hide password" else "Show password",
                                    )
                                }
                            },
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(modifier = Modifier.height(8.dp))
                        var changeNewPasswordVisible by remember { mutableStateOf(false) }
                        OutlinedTextField(
                            value = newPassword,
                            onValueChange = { viewModel.newPassword.value = it },
                            label = { Text("New password") },
                            singleLine = true,
                            visualTransformation = if (changeNewPasswordVisible) VisualTransformation.None else PasswordVisualTransformation(),
                            trailingIcon = {
                                IconButton(onClick = { changeNewPasswordVisible = !changeNewPasswordVisible }) {
                                    Icon(
                                        imageVector = if (changeNewPasswordVisible) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                                        contentDescription = if (changeNewPasswordVisible) "Hide password" else "Show password",
                                    )
                                }
                            },
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(modifier = Modifier.height(8.dp))
                        var changeConfirmPasswordVisible by remember { mutableStateOf(false) }
                        OutlinedTextField(
                            value = confirmPassword,
                            onValueChange = { viewModel.confirmPassword.value = it },
                            label = { Text("Confirm new password") },
                            singleLine = true,
                            visualTransformation = if (changeConfirmPasswordVisible) VisualTransformation.None else PasswordVisualTransformation(),
                            trailingIcon = {
                                IconButton(onClick = { changeConfirmPasswordVisible = !changeConfirmPasswordVisible }) {
                                    Icon(
                                        imageVector = if (changeConfirmPasswordVisible) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                                        contentDescription = if (changeConfirmPasswordVisible) "Hide password" else "Show password",
                                    )
                                }
                            },
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(modifier = Modifier.height(12.dp))
                        Button(
                            onClick = { viewModel.changePassword() },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Change Password")
                        }
                    }
                }
            }
            Spacer(modifier = Modifier.height(24.dp))
            SectionHeader("Backup")
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.3f),
                ),
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    OutlinedButton(
                        onClick = {
                            viewModel.showExportPasswordDialog.value = true
                        },
                        modifier = Modifier.fillMaxWidth(),
                        enabled = !isBackupInProgress,
                    ) {
                        Text("Export Backup")
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                    OutlinedButton(
                        onClick = {
                            if (!isBackupInProgress) {
                                importLauncher.launch(arrayOf("application/octet-stream", "*/*"))
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Import Backup")
                    }
                }
            }
            if (isBackupInProgress) {
                backupProgress?.let { progress ->
                    Spacer(modifier = Modifier.height(24.dp))
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        colors = CardDefaults.cardColors(
                            containerColor = MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.3f),
                        ),
                    ) {
                        Column(modifier = Modifier.padding(16.dp)) {
                            Text(
                                text = progress.phase,
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.Medium,
                            )
                            Spacer(modifier = Modifier.height(8.dp))
                            LinearProgressIndicator(
                                progress = { progress.fraction },
                                modifier = Modifier.fillMaxWidth(),
                            )
                            if (progress.detail.isNotBlank()) {
                                Spacer(modifier = Modifier.height(4.dp))
                                Text(
                                    text = progress.detail,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }
            }
            Spacer(modifier = Modifier.height(24.dp))
            SectionHeader("Search")
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                ),
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Text(
                        text = "Rebuild the full-text search index if search results are missing or outdated.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(modifier = Modifier.height(12.dp))
                    OutlinedButton(
                        onClick = { viewModel.rebuildSearchIndex() },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Rebuild Search Index")
                    }
                }
            }
            Spacer(modifier = Modifier.height(24.dp))
            SectionHeader("Export Documents")
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.3f),
                ),
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Text(
                        text = "Export selected documents to a ZIP file",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(modifier = Modifier.height(12.dp))
                    OutlinedButton(
                        onClick = onNavigateToExport,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Select Documents to Export")
                    }
                }
            }
            Spacer(modifier = Modifier.height(24.dp))
            SectionHeader("Privacy")
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.3f),
                ),
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Allow screenshots",
                            style = MaterialTheme.typography.bodyLarge,
                        )
                        Switch(
                            checked = screenshotsEnabled,
                            onCheckedChange = { enabled ->
                                screenshotsEnabled = enabled
                                AppPreferencesStore.setScreenshotsEnabled(context, enabled)
                            },
                        )
                    }
                }
            }
            Spacer(modifier = Modifier.height(24.dp))
            SectionHeader("Security")
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.3f),
                ),
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Automatic locking", style = MaterialTheme.typography.bodyLarge)
                        Switch(
                            checked = securitySettings.autoLockEnabled,
                            onCheckedChange = { enabled ->
                                val next = securitySettings.copy(autoLockEnabled = enabled)
                                securitySettings = next
                                app?.idleLockManager?.applySettings(next) ?: com.librecrate.app.data.SecuritySettingsStore.save(context, next)
                            },
                        )
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Inactivity timeout", style = MaterialTheme.typography.bodyLarge)
                        TextButton(onClick = { showTimeoutPicker = true }) {
                            Text(if (securitySettings.autoLockEnabled) "${securitySettings.timeoutMinutes} min" else "Disabled")
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Pause while reading", style = MaterialTheme.typography.bodyLarge)
                        Switch(
                            checked = securitySettings.pauseWhileReading,
                            onCheckedChange = { enabled ->
                                val next = securitySettings.copy(pauseWhileReading = enabled)
                                securitySettings = next
                                app?.idleLockManager?.applySettings(next) ?: com.librecrate.app.data.SecuritySettingsStore.save(context, next)
                            },
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Lock on screen off / suspend", style = MaterialTheme.typography.bodyLarge)
                        Switch(
                            checked = securitySettings.lockOnSuspend,
                            onCheckedChange = { enabled ->
                                val next = securitySettings.copy(lockOnSuspend = enabled)
                                securitySettings = next
                                app?.idleLockManager?.applySettings(next) ?: com.librecrate.app.data.SecuritySettingsStore.save(context, next)
                            },
                        )
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                    OutlinedButton(
                        onClick = { app?.lockSession() },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Lock now")
                    }
                }
            }
            if (showTimeoutPicker) {
                AlertDialog(
                    onDismissRequest = { showTimeoutPicker = false },
                    title = { Text("Inactivity timeout") },
                    text = {
                        Column {
                            SecuritySettings().allowedTimeouts.forEach { minutes ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable {
                                            val next = securitySettings.copy(
                                                autoLockEnabled = true,
                                                timeoutMinutes = minutes,
                                            )
                                            securitySettings = next
                                            app?.idleLockManager?.applySettings(next) ?: com.librecrate.app.data.SecuritySettingsStore.save(context, next)
                                            showTimeoutPicker = false
                                        }
                                        .padding(vertical = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    RadioButton(
                                        selected = securitySettings.autoLockEnabled && securitySettings.timeoutMinutes == minutes,
                                        onClick = null,
                                    )
                                    Spacer(modifier = Modifier.width(8.dp))
                                    Text("$minutes minutes")
                                }
                            }
                        }
                    },
                    confirmButton = { TextButton(onClick = { showTimeoutPicker = false }) { Text("Close") } },
                )
            }
            Spacer(modifier = Modifier.height(24.dp))
            AboutSection(context)
        }
    }
}
@Composable
private fun SectionHeader(title: String) {
    Text(
        text = title,
        style = MaterialTheme.typography.titleSmall,
        fontWeight = FontWeight.Bold,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(bottom = 8.dp),
    )
}
@Composable
private fun AboutSection(context: Context) {
    val versionName = remember {
        try {
            context.packageManager.getPackageInfo(context.packageName, 0).versionName
        } catch (e: Exception) {
            ErrorLogger.logWarning(context, "SettingsScreen", "Failed to get version name", e)
            "?"
        }
    }
    Text(
        text = "About",
        style = MaterialTheme.typography.titleMedium,
        fontWeight = FontWeight.SemiBold,
    )
    Spacer(Modifier.height(8.dp))
    Card(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(16.dp)) {
            Text(
                text = "Version $versionName",
                style = MaterialTheme.typography.bodyLarge,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = "AGPL-3.0-only",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = "github.com/DavidNeurieder/LibreCrate",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.clickable {
                    val intent = Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/DavidNeurieder/LibreCrate"))
                    context.startActivity(intent)
                },
            )
        }
    }
}
