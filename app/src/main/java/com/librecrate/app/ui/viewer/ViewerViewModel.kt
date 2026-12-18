package com.librecrate.app.ui.viewer
import android.app.Application
import com.librecrate.app.util.ErrorLogger
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.SessionStore
import com.librecrate.app.data.model.Document
import com.librecrate.app.data.model.DocumentType
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File


class ViewerViewModel @JvmOverloads constructor(
    application: Application,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) : AndroidViewModel(application) {
    private val app = application as LibreCrateApplication
    private val vault = app.vaultRepository
    private val _document = MutableStateFlow<Document?>(null)
    val document: StateFlow<Document?> = _document.asStateFlow()
    private val _decryptedFile = MutableStateFlow<File?>(null)
    val decryptedFile: StateFlow<File?> = _decryptedFile.asStateFlow()
    private val _isLoading = MutableStateFlow(false)
    val isLoading: StateFlow<Boolean> = _isLoading.asStateFlow()
    private val _error = MutableStateFlow<String?>(null)
    val error: StateFlow<String?> = _error.asStateFlow()
    fun loadDocument(documentId: String, isNewNote: Boolean = false) {
        viewModelScope.launch {
            _isLoading.value = true
            _error.value = null
            var doc = withContext(ioDispatcher) { vault.getDocument(documentId) }
            if (doc == null) {
                if (isNewNote) {
                    val content = ""
                    val imported = withContext(ioDispatcher) {
                        vault.importDocument(
                            id = documentId,
                            title = "New Note",
                            fileData = content.encodeToByteArray(),
                            mimeType = "text/markdown",
                            author = "",
                            description = "",
                            textContent = content,
                        )
                    }
                    if (imported != null) {
                        val noteId = imported
                        doc = vault.getDocument(noteId) ?: com.librecrate.app.data.model.Document(
                            id = noteId,
                            title = "New Note",
                            fileName = "note.md",
                            mimeType = "text/markdown",
                        )
                        val emptyFile = File(app.cacheDir, "viewer_${noteId}_${doc.fileName}")
                        if (emptyFile.exists()) emptyFile.delete()
                        emptyFile.deleteOnExit()
                        emptyFile.writeText("")
                        _decryptedFile.value = emptyFile
                        _document.value = doc
                        SessionStore.saveLastDocumentId(app, doc.id)
                        _isLoading.value = false; return@launch
                    }
                    ErrorLogger.logWarning(app, TAG, "Failed to create new note for id=$documentId")
                    _error.value = "Failed to create note"
                    _isLoading.value = false; return@launch
                }
                ErrorLogger.logWarning(app, TAG, "Document not found for id=$documentId")
                SessionStore.clearLastDocumentId(app)
                _error.value = "Document not found"
                _isLoading.value = false; return@launch
            }
            _document.value = doc
            val decrypted = withContext(ioDispatcher) {
                val fileData = vault.exportDocumentFile(doc.id) ?: return@withContext null
                // Best-effort cleanup of stale decrypted viewer files (left behind when
                // a file was handed off to EpubReaderActivity). Avoid deleting recent files.
                app.cacheDir.listFiles { f -> f.name.startsWith("viewer_") }?.forEach { stale ->
                    val ageMs = System.currentTimeMillis() - stale.lastModified()
                    if (ageMs > 60 * 60 * 1000L) runCatching { stale.delete() }
                }
                val tempFile = File(app.cacheDir, "viewer_${doc.id}_${doc.fileName}")
                if (tempFile.exists()) tempFile.delete()
                tempFile.deleteOnExit()
                tempFile.writeBytes(fileData)
                tempFile
            }
            if (decrypted == null) {
                _error.value = "Failed to read document file"
                _isLoading.value = false; return@launch
            }
            _decryptedFile.value = decrypted
            withContext(ioDispatcher) {
                vault.updateDocument(doc.id, doc.title, doc.isFavorite)
                vault.setReadingPosition(doc.id, doc.readingPosition ?: "")
                vault.setCurrentPage(doc.id, doc.currentPage)
                SessionStore.saveLastDocumentId(app, doc.id)
            }
            _isLoading.value = false
        }
    }
    fun toggleFavorite() {
        val doc = _document.value ?: return
        viewModelScope.launch {
            vault.updateDocument(doc.id, doc.title, !doc.isFavorite)
            _document.value = doc.copy(isFavorite = !doc.isFavorite)
        }
    }
    fun toggleArchive() {
        val doc = _document.value ?: return
        viewModelScope.launch {
            val newValue = !doc.isArchived
            if (vault.setDocumentArchived(doc.id, newValue)) {
                _document.value = doc.copy(isArchived = newValue)
            }
        }
    }
    fun renameDocument(newTitle: String) {
        val doc = _document.value ?: return
        viewModelScope.launch {
            vault.updateDocument(doc.id, newTitle, doc.isFavorite)
            _document.value = doc.copy(title = newTitle)
        }
    }
    fun deleteDocument() {
        val doc = _document.value ?: return
        viewModelScope.launch {
            vault.deleteDocumentFull(doc.id)
            _document.value = null
        }
    }
    fun saveReadingPosition(page: Int) {
        val doc = _document.value ?: return
        viewModelScope.launch {
            vault.setCurrentPage(doc.id, page)
            vault.updateDocument(doc.id, doc.title, doc.isFavorite)
            _document.value = doc.copy(currentPage = page)
        }
    }
    fun saveReadingPositionJson(positionJson: String) {
        val doc = _document.value ?: return
        viewModelScope.launch {
            vault.setReadingPosition(doc.id, positionJson)
            _document.value = doc.copy(readingPosition = positionJson, lastOpenedAt = System.currentTimeMillis())
        }
    }
    fun getDocumentType(): DocumentType {
        val mime = _document.value?.mimeType ?: return DocumentType.UNKNOWN
        return DocumentType.fromMimeType(mime)
    }

    // --- In-document search (segment/location aware) ---
    data class InDocumentHit(val pageNumber: Int, val snippet: String, val locationLabel: String)

    private val _searchQuery = MutableStateFlow("")
    val searchQuery: StateFlow<String> = _searchQuery.asStateFlow()
    private val _searchHits = MutableStateFlow<List<InDocumentHit>>(emptyList())
    val searchHits: StateFlow<List<InDocumentHit>> = _searchHits.asStateFlow()
    private val _currentHitIndex = MutableStateFlow(0)
    val currentHitIndex: StateFlow<Int> = _currentHitIndex.asStateFlow()

    fun searchInDocument(query: String) {
        _searchQuery.value = query
        val docId = _document.value?.id ?: return
        if (query.length < 2) {
            _searchHits.value = emptyList()
            _currentHitIndex.value = 0
            return
        }
        viewModelScope.launch {
            val hits = withContext(ioDispatcher) { vault.searchDocumentHits(docId, query) }
            _searchHits.value = hits.map {
                InDocumentHit(
                    pageNumber = it.pageNumber ?: 0,
                    snippet = it.snippet,
                    locationLabel = it.locationLabel,
                )
            }
            _currentHitIndex.value = 0
        }
    }

    fun nextHit() {
        val size = _searchHits.value.size
        if (size == 0) return
        _currentHitIndex.value = (_currentHitIndex.value + 1) % size
    }

    fun prevHit() {
        val size = _searchHits.value.size
        if (size == 0) return
        _currentHitIndex.value = (_currentHitIndex.value - 1 + size) % size
    }

    fun selectHit(index: Int) {
        val size = _searchHits.value.size
        if (index in 0 until size) _currentHitIndex.value = index
    }

    fun clearSearch() {
        _searchQuery.value = ""
        _searchHits.value = emptyList()
        _currentHitIndex.value = 0
    }

    override fun onCleared() {
        super.onCleared()
        cleanupTempFiles()
    }
    /**
     * Release ownership of the decrypted temp file without deleting it.
     * Used when handing the file to a separate Activity (e.g. EPUB reader).
     */
    fun releaseDecryptedFile() {
        _decryptedFile.value = null
    }

    fun cleanupTempFiles() {
        _decryptedFile.value?.let { file ->
            try { if (file.exists()) file.delete() } catch (e: Exception) { ErrorLogger.logWarning(app, TAG, "cleanupTempFiles failed", e) }
        }
    }
    companion object {
        private const val TAG = "ViewerViewModel"
    }
}
