package com.librecrate.app.ui.quickcapture

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import com.librecrate.app.LibreCrateApplication
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

class QuickCaptureViewModel(application: Application) : AndroidViewModel(application) {
    private val vault = (application as LibreCrateApplication).vaultRepository
    var text by mutableStateOf("")
    private val _noteId = MutableStateFlow<String?>(null)
    val noteId: StateFlow<String?> = _noteId.asStateFlow()

    suspend fun save(): String? {
        val text = this.text.trim()
        if (text.isEmpty()) return null
        val firstLine = text.lineSequence().firstOrNull { it.isNotBlank() }
            ?.trim()
            ?.removePrefix("#")
            ?.take(80)
            ?.ifBlank { "Quick note" }
            ?: "Quick note"
        val id = java.util.UUID.randomUUID().toString()
        val created = vault.importDocument(
            id = id,
            title = firstLine,
            fileData = text.toByteArray(),
            mimeType = "text/markdown",
            author = "",
            description = firstLine,
            textContent = text,
        )
        _noteId.value = created
        return created
    }
}
