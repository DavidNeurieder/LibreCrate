package com.librecrate.app.ui.library

import android.app.Application
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.import.DocumentImporter
import com.librecrate.app.data.model.Document
import com.librecrate.app.util.ErrorLogger
import com.librecrate.app.data.model.DocumentType
import com.librecrate.app.data.model.Tag
import com.librecrate.app.data.model.SearchResultItem
import com.librecrate.app.data.model.SearchResultMatch
import com.librecrate.app.ui.common.ThumbnailCache
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.withContext
enum class SortOption(val label: String) {
    NAME_ASC("Name A-Z"),
    NAME_DESC("Name Z-A"),
    RECENTLY_OPENED("Recently opened"),
    DATE_MODIFIED("Recently edited"),
    DATE_NEWEST("Newest first"),
    DATE_OLDEST("Oldest first"),
}

class LibraryViewModel @JvmOverloads constructor(application: Application, private val searchDebounceMs: Long = 300) : AndroidViewModel(application) {
    companion object { private const val TAG = "LibraryViewModel" }
    private val app = application as LibreCrateApplication
    private val vault = app.vaultRepository

    private val _isLoading = MutableStateFlow(true)
    val isLoading: StateFlow<Boolean> = _isLoading.asStateFlow()

    val searchQuery = MutableStateFlow("")
    val selectedSort = MutableStateFlow(SortOption.DATE_MODIFIED)
    val filterType = MutableStateFlow<DocumentType?>(null)
    val favoritesOnly = MutableStateFlow(false)
    val showArchivedOnly = MutableStateFlow(false)
    val selectedTag = MutableStateFlow<String?>(null)

    private val _tags = MutableStateFlow<List<Tag>>(emptyList())
    val tags: StateFlow<List<Tag>> = _tags.asStateFlow()

    private val _tagFiltered = MutableStateFlow<List<Document>>(emptyList())
    val tagFiltered: StateFlow<List<Document>> = _tagFiltered.asStateFlow()

    val documents: StateFlow<List<Document>> = combine(
        combine(vault.documents, searchQuery, selectedSort) { docs, query, sort -> Triple(docs, query, sort) },
        combine(filterType, favoritesOnly, showArchivedOnly) { type, favs, archivedOnly -> Triple(type, favs, archivedOnly) },
    ) { left, right ->
        val (docs, query, sort) = left
        val (type, favs, archivedOnly) = right
        var result = docs.filter { it.isArchived == archivedOnly }
        if (query.isNotBlank()) {
            val q = query.lowercase()
            result = result.filter { doc ->
                doc.title.lowercase().contains(q) ||
                doc.author.lowercase().contains(q) ||
                doc.description.lowercase().contains(q)
            }
        }
        if (type != null) {
            result = result.filter { doc ->
                if (type.mimeType.endsWith("/*")) {
                    doc.mimeType.startsWith(type.mimeType.removeSuffix("/*"))
                } else doc.mimeType == type.mimeType
            }
        }
        if (favs) result = result.filter { it.isFavorite }
        when (sort) {
            SortOption.NAME_ASC -> result.sortedBy { it.title.lowercase() }
            SortOption.NAME_DESC -> result.sortedByDescending { it.title.lowercase() }
            SortOption.DATE_MODIFIED -> result.sortedByDescending { it.modifiedAt }
            SortOption.DATE_NEWEST -> result.sortedByDescending { it.importedAt }
            SortOption.DATE_OLDEST -> result.sortedBy { it.importedAt }
            SortOption.RECENTLY_OPENED -> result.sortedByDescending { it.lastOpenedAt }
        }
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), emptyList())

    @OptIn(kotlinx.coroutines.FlowPreview::class, kotlinx.coroutines.ExperimentalCoroutinesApi::class)
    val searchResults: StateFlow<List<SearchResultItem>> = searchQuery
        .debounce(searchDebounceMs)
        .flatMapLatest { query ->
            if (query.length < 3) return@flatMapLatest flowOf(emptyList())
            flow {
                val docs = vault.documents.first()
                val docMap = docs.associateBy { it.id }
                val hits = vault.searchLibraryHits(query)
                val grouped = linkedMapOf<String, MutableList<SearchResultMatch>>()
                val titles = mutableMapOf<String, String>()
                for (hit in hits) {
                    titles.putIfAbsent(hit.documentId, hit.title)
                    grouped.getOrPut(hit.documentId) { mutableListOf() }
                        .add(SearchResultMatch(snippet = hit.snippet, pageNumber = hit.pageNumber ?: 0))
                }
                emit(grouped.map { (id, matches) ->
                    val doc = docMap[id]
                    SearchResultItem(
                        id = id,
                        title = titles[id] ?: doc?.title ?: "",
                        mimeType = doc?.mimeType ?: "",
                        pageCount = doc?.pageCount ?: 0,
                        author = doc?.author ?: "",
                        thumbnailPath = doc?.thumbnailPath,
                        matches = matches,
                    )
                })
            }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), emptyList())

    init {
        viewModelScope.launch {
            vault.documents.collect { _isLoading.value = false }
        }
        viewModelScope.launch {
            vault.tags.collect { _tags.value = it }
        }
        viewModelScope.launch {
            selectedTag.collect { tag ->
                _tagFiltered.value = if (tag != null) vault.getDocumentsForTag(tag) else emptyList()
            }
        }
    }

    fun toggleFavorite(document: Document) {
        viewModelScope.launch { vault.updateDocument(document.id, document.title, !document.isFavorite) }
    }

    fun toggleArchive(document: Document) {
        viewModelScope.launch { vault.setDocumentArchived(document.id, !document.isArchived) }
    }

    fun deleteDocument(document: Document) {
        viewModelScope.launch { vault.deleteDocumentFull(document.id) }
    }

    fun setSort(sort: SortOption) { selectedSort.value = sort }
    fun setFilter(type: DocumentType?) { filterType.value = type }
    fun search(query: String) { searchQuery.value = query }
    fun setShowArchivedOnly(value: Boolean) { showArchivedOnly.value = value }
    fun setTagFilter(tag: String?) { selectedTag.value = tag }

    suspend fun createOrOpenDailyNote(): String {
        val title = java.time.LocalDate.now().toString()
        val existing = vault.documents.first().firstOrNull {
            it.title == title && it.mimeType == "text/markdown" && !it.isArchived
        }
        if (existing != null) return existing.id
        val id = java.util.UUID.randomUUID().toString()
        val content = "# $title\n\n"
        vault.importDocument(
            id = id,
            title = title,
            fileData = content.toByteArray(),
            mimeType = "text/markdown",
            author = "",
            description = title,
            textContent = content,
        )
        return id
    }

    suspend fun createNoteFromSharedText(text: String): String {
        val firstLine = text.lineSequence().firstOrNull { it.isNotBlank() }?.trim().orEmpty()
        val title = firstLine.removePrefix("#").trim().take(80).ifBlank {
            "Shared note ${java.time.LocalDate.now()}"
        }
        val id = java.util.UUID.randomUUID().toString()
        vault.importDocument(
            id = id,
            title = title,
            fileData = text.toByteArray(),
            mimeType = "text/markdown",
            author = "",
            description = title,
            textContent = text,
        )
        return id
    }

    /**
     * False while the vault is locked. Imports have to wait for it: the system
     * picker backgrounds the app, which locks the vault, so a selection made in
     * the picker only becomes importable after the password was entered again.
     */
    val isVaultOpen: Boolean get() = vault.isOpen()

    private val _snackbarMessage = MutableStateFlow<String?>(null)
    val snackbarMessage: StateFlow<String?> = _snackbarMessage.asStateFlow()

    fun importDocuments(uris: List<Uri>) {
        viewModelScope.launch {
            var successCount = 0
            var duplicateCount = 0
            var failCount = 0
            for (uri in uris) {
                try {
                    val mimeType = withContext(Dispatchers.IO) { app.contentResolver.getType(uri) ?: "application/octet-stream" }
                    when (app.documentImporter.importDocument(uri, mimeType)) {
                        is DocumentImporter.ImportResult.Success -> successCount++
                        is DocumentImporter.ImportResult.Duplicate -> duplicateCount++
                        null -> failCount++
                    }
                } catch (e: Exception) { ErrorLogger.logWarning(app, TAG, "importDocuments failed", e); failCount++ }
            }
            _snackbarMessage.value = when {
                duplicateCount > 0 && successCount == 0 && failCount == 0 -> "Duplicate not imported again"
                failCount == 0 -> "Imported $successCount document${if (successCount != 1) "s" else ""}"
                successCount == 0 -> "Import failed"
                else -> "Imported $successCount document${if (successCount != 1) "s" else ""}, $failCount failed"
            }
        }
    }

    fun clearSnackbarMessage() { _snackbarMessage.value = null }

    private val _thumbnails = MutableStateFlow<Map<String, ImageBitmap>>(emptyMap())
    val thumbnails: StateFlow<Map<String, ImageBitmap>> = _thumbnails.asStateFlow()
    private val thumbnailSemaphore = Semaphore(4)

    fun loadThumbnail(documentId: String) {
        viewModelScope.launch {
            val cached = ThumbnailCache.get(documentId)
            if (cached != null) {
                _thumbnails.value = _thumbnails.value + (documentId to cached.asImageBitmap())
                return@launch
            }
            thumbnailSemaphore.acquire()
            try {
                val bitmap = withContext(Dispatchers.IO) {
                    val thumbData = vault.loadThumbnail(documentId)
                    if (thumbData != null) BitmapFactory.decodeByteArray(thumbData, 0, thumbData.size) else null
                }
                if (bitmap != null) {
                    ThumbnailCache.put(documentId, bitmap)
                    _thumbnails.value = _thumbnails.value + (documentId to bitmap.asImageBitmap())
                    if (_thumbnails.value.size > 100) {
                        val toEvict = _thumbnails.value.keys.sorted().take(_thumbnails.value.size - 50)
                        _thumbnails.value = _thumbnails.value - toEvict.toSet()
                    }
                }
            } finally { thumbnailSemaphore.release() }
        }
    }
}
