package com.librecrate.app
import android.app.Application
import com.librecrate.app.data.encryption.EncryptionManager
import com.librecrate.app.data.import.DocumentImporter
import com.librecrate.app.data.security.IdleLockManager
import com.librecrate.app.data.vault.VaultRepository
import com.librecrate.app.domain.BackupManager
import com.librecrate.app.util.ErrorLogger
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow


class LibreCrateApplication : Application() {
    private val encryptionManagerLazy = lazy { EncryptionManager(this) }
    val encryptionManager: EncryptionManager by encryptionManagerLazy

    private val vaultRepositoryLazy = lazy { VaultRepository(this) }
    val vaultRepository: VaultRepository by vaultRepositoryLazy

    private val idleLockManagerLazy = lazy {
        IdleLockManager(this) { _ -> lockSession() }.also { it.start() }
    }
    val idleLockManager: IdleLockManager by idleLockManagerLazy

    val documentImporter: DocumentImporter by lazy {
        DocumentImporter(this, vaultRepository)
    }
    val backupManager: BackupManager by lazy {
        BackupManager(this, encryptionManager, vaultRepository)
    }

    // True once the session has been locked (the app left the foreground) until
    // it is opened again. Observed by MainActivity to re-ask for the password:
    // the Activity is reused on return (launchMode="singleTop"), so it would
    // otherwise stay on the library screen with a closed vault.
    private val _sessionLocked = MutableStateFlow(false)
    val sessionLocked: StateFlow<Boolean> = _sessionLocked.asStateFlow()

    suspend fun openVault(): Boolean {
        val masterKey = encryptionManager.getMasterKeyForSession() ?: return false
        val opened = vaultRepository.open(masterKey)
        if (opened) {
            _sessionLocked.value = false
            idleLockManager.onUnlock()
        }
        return opened
    }

    /**
     * Locks the session: zeroizes the master key, tears down the open SQLCipher
     * connection (PR 6) and marks the session as locked so the UI asks for the
     * password again when the app is brought back to the foreground.
     */
    fun lockSession() {
        if (encryptionManagerLazy.isInitialized()) encryptionManager.lock()
        if (vaultRepositoryLazy.isInitialized()) vaultRepository.close()
        if (idleLockManagerLazy.isInitialized()) {
            idleLockManager.onLockComplete()
        }
        _sessionLocked.value = true
    }

    fun isIdleLockManagerInitialized(): Boolean = idleLockManagerLazy.isInitialized()
    fun isEncryptionManagerInitialized(): Boolean = encryptionManagerLazy.isInitialized()

    override fun onCreate() {
        super.onCreate()
        instance = this
        // Encryption/vault/idle-lock components are lazily initialized on first
        // use so the unlock screen can render before libvault_native.so is loaded.
        ErrorLogger.installGlobalHandler(this)
    }

    companion object {
        lateinit var instance: LibreCrateApplication
            private set
        private const val TAG = "LibreCrateApp"
    }
}
