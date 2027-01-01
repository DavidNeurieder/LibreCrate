package com.librecrate.app.data.encryption

import android.content.Context
import java.io.File

class EncryptionManager(context: Context) : KeyManager {

    private val inner: RustKeyManager = RustKeyManager(
        keyStore = FileKeyStore(File(context.filesDir, KEY_DIR)),
        crypto = AndroidKeyStoreCryptographer(context),
    )

    override fun isPasswordSet(): Boolean = inner.isPasswordSet()
    override fun isFirstLaunch(): Boolean = inner.isFirstLaunch()
    override fun initializeDeviceKeyMode() = inner.initializeDeviceKeyMode()
    override fun initializeWithPassword(password: String): Boolean = inner.initializeWithPassword(password)
    override fun getMasterKeyForSession(): ByteArray? = inner.getMasterKeyForSession()
    override fun setPassword(password: String): Boolean = inner.setPassword(password)
    override fun verifyPassword(password: String): Boolean = inner.verifyPassword(password)
    override fun changePassword(oldPassword: String, newPassword: String): Boolean =
        inner.changePassword(oldPassword, newPassword)
    override fun disablePassword(): Boolean = inner.disablePassword()
    override fun lock() = inner.lock()
    override fun ensureParamsToml() = inner.ensureParamsToml()

    fun setupDeviceKeyForDailyUnlock(): Boolean = inner.setupDeviceKeyForDailyUnlock()
    fun resolveDeviceKeyForBackup(): ByteArray? = inner.resolveDeviceKeyForBackup()

    companion object {
        private const val KEY_DIR = "encryption"
        private const val SALT_FILE = "salt"
        private const val WRAPPED_KEY_FILE = "wrapped_master_key"

        /**
         * File-only check that avoids constructing the Rust/UniFFI key manager
         * (and loading the native library) during app startup.
         */
        fun isPasswordConfigured(context: Context): Boolean {
            val dir = File(context.filesDir, KEY_DIR)
            return File(dir, SALT_FILE).exists() && File(dir, WRAPPED_KEY_FILE).exists()
        }
    }
}
