package com.librecrate.app.data.vault
import android.content.Context
import com.librecrate.app.data.model.Collection
import com.librecrate.app.util.ErrorLogger
import com.librecrate.app.data.model.Document
import com.librecrate.app.data.model.Tag
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.vault_native.*
import java.io.File
import java.util.concurrent.atomic.AtomicLong


class VaultRepository(private val context: Context) {
    private var handle: DbHandle? = null
    private val version = AtomicLong(0)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val _documents = MutableStateFlow<List<Document>>(emptyList())
    val documents: Flow<List<Document>> = _documents.asStateFlow()
    private val _collections = MutableStateFlow<List<Collection>>(emptyList())
    val collections: Flow<List<Collection>> = _collections.asStateFlow()
    private val _tags = MutableStateFlow<List<Tag>>(emptyList())
    val tags: Flow<List<Tag>> = _tags.asStateFlow()
    val filesDir: File get() = File(context.filesDir, "files")
    val encryptionDir: File get() = File(context.filesDir, "encryption")
    val databaseDir: File get() = context.getDatabasePath("librecrate.db").parentFile
        ?: File(context.filesDir, "databases")
    suspend fun open(masterKey: ByteArray): Boolean = withContext(Dispatchers.IO) {
        try {
            val dbPath = context.getDatabasePath("librecrate.db").absolutePath
            File(dbPath).parentFile?.mkdirs()
            handle = DbHandle.createEncrypted(dbPath, masterKey)
            refreshAll()
            // Best-effort: build per-location search segments for legacy indexed docs.
            // Run in background so vault open / ebook loading is not blocked.
            scope.launch {
                runCatching { backfillSearchSegments() }
                    .onFailure { ErrorLogger.logWarning(context, TAG, "Background search backfill failed", it) }
            }
            true
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "Failed to open DB", e)
            false
        }
    }
    suspend fun reopen(masterKey: ByteArray): Boolean = withContext(Dispatchers.IO) {
        close()
        open(masterKey)
    }
    fun close() {
        handle?.close()
        handle = null
    }
    fun invalidate() {
        version.incrementAndGet()
    }
    // -----------------------------------------------------------------------
    // Documents
    // -----------------------------------------------------------------------
    suspend fun listDocuments(): List<Document> = withContext(Dispatchers.IO) {
        val h = handle ?: return@withContext emptyList()
        h.listDocuments().map { it.toUiModel() }
    }
    suspend fun listDocumentsFiltered(
        limit: Long,
        offset: Long,
        collectionId: String? = null,
        favoriteOnly: Boolean = false,
        tagId: String? = null,
    ): List<Document> = withContext(Dispatchers.IO) {
        val h = handle ?: return@withContext emptyList()
        h.listDocumentsFiltered(limit, offset, collectionId, favoriteOnly, tagId)
            .map { it.toUiModel() }
    }
    suspend fun getDocument(id: String): Document? = withContext(Dispatchers.IO) {
        handle?.getDocument(id)?.toUiModel()
    }
    suspend fun findDocumentByHash(hash: String): Document? = withContext(Dispatchers.IO) {
        handle?.findDocumentByHash(hash)?.toUiModel()
    }
    suspend fun addDocument(doc: Document): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.addDocument(doc.toFfi())
            refreshAll()
            true
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "addDocument failed", e); false
        }
    }
    suspend fun addDocumentFull(doc: Document, textContent: String?): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.addDocumentFull(doc.toFfi(), textContent)
            refreshAll()
            true
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "addDocumentFull failed", e); false
        }
    }
    suspend fun deleteDocument(id: String): Boolean = withContext(Dispatchers.IO) {
        val deleted = handle?.deleteDocument(id) ?: false
        if (deleted) refreshAll()
        deleted
    }
    suspend fun setDocumentArchived(id: String, isArchived: Boolean): Boolean = withContext(Dispatchers.IO) {
        val result = try { handle?.setDocumentArchived(id, isArchived) ?: false } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "setDocumentArchived failed", e); false
        }
        if (result) refreshAll()
        result
    }

    suspend fun listNoteBacklinks(noteId: String): List<NoteLinkRow> = withContext(Dispatchers.IO) {
        try { handle?.listNoteBacklinks(noteId) ?: emptyList() } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "listNoteBacklinks failed", e); emptyList()
        }
    }

    suspend fun listNoteOutgoingLinks(noteId: String): List<NoteLinkRow> = withContext(Dispatchers.IO) {
        try { handle?.listNoteOutgoingLinks(noteId) ?: emptyList() } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "listNoteOutgoingLinks failed", e); emptyList()
        }
    }

    suspend fun listNoteTasks(noteId: String): List<NoteTaskRow> = withContext(Dispatchers.IO) {
        try { handle?.listNoteTasks(noteId) ?: emptyList() } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "listNoteTasks failed", e); emptyList()
        }
    }

    suspend fun listOpenTasks(): List<NoteTaskRow> = withContext(Dispatchers.IO) {
        try { handle?.listOpenTasks() ?: emptyList() } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "listOpenTasks failed", e); emptyList()
        }
    }

    suspend fun listAllTasks(): List<NoteTaskRow> = withContext(Dispatchers.IO) {
        try { handle?.listAllTasks() ?: emptyList() } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "listAllTasks failed", e); emptyList()
        }
    }

    suspend fun toggleNoteTask(id: String, lineNo: Int): Boolean = withContext(Dispatchers.IO) {
        val result = try { handle?.toggleNoteTask(context.filesDir.absolutePath, id, lineNo) ?: false } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "toggleNoteTask failed", e); false
        }
        if (result) refreshAll()
        result
    }

    suspend fun saveNoteRevision(noteId: String, content: String): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.saveNoteRevision(
                id = java.util.UUID.randomUUID().toString(),
                noteId = noteId,
                content = content,
                createdAt = System.currentTimeMillis(),
            )
            true
        } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "saveNoteRevision failed", e); false
        }
    }

    suspend fun listNoteRevisions(noteId: String, limit: Int = 20): List<uniffi.vault_native.NoteRevisionRow> = withContext(Dispatchers.IO) {
        try { handle?.listNoteRevisions(noteId, limit.toUInt()) ?: emptyList() } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "listNoteRevisions failed", e); emptyList()
        }
    }

    suspend fun getNoteRevision(revisionId: String): uniffi.vault_native.NoteRevisionRow? = withContext(Dispatchers.IO) {
        try { handle?.getNoteRevision(revisionId) } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "getNoteRevision failed", e); null
        }
    }

    suspend fun saveNoteDraft(noteId: String, content: String): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.saveNoteDraft(noteId = noteId, content = content, updatedAt = System.currentTimeMillis())
            true
        } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "saveNoteDraft failed", e); false
        }
    }

    suspend fun getNoteDraft(noteId: String): String? = withContext(Dispatchers.IO) {
        try { handle?.getNoteDraft(noteId)?.content } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "getNoteDraft failed", e); null
        }
    }

    suspend fun deleteNoteDraft(noteId: String): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.deleteNoteDraft(noteId)
            true
        } catch (e: Exception) {
            ErrorLogger.logWarning(context, TAG, "deleteNoteDraft failed", e); false
        }
    }

    suspend fun documentCount(): Int = withContext(Dispatchers.IO) {
        listDocuments().size
    }
    suspend fun listCollections(): List<Collection> = withContext(Dispatchers.IO) {
        handle?.listCollections()?.map { it.toUiModel() } ?: emptyList()
    }
    suspend fun listTags(): List<Tag> = withContext(Dispatchers.IO) {
        handle?.listTags()?.map { it.toUiModel() } ?: emptyList()
    }
    // -----------------------------------------------------------------------
    // Rich updates
    // -----------------------------------------------------------------------
    suspend fun updateDocument(
        id: String, title: String, isFavorite: Boolean,
    ): Boolean = withContext(Dispatchers.IO) {
        try {
            val result = handle?.updateDocument(id, title, isFavorite) ?: false
            if (result) refreshAll()
            result
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "updateDocument failed", e); false
        }
    }
    suspend fun updateDocumentFull(
        id: String, title: String, author: String, description: String,
        collectionId: String?, isFavorite: Boolean, isConflict: Boolean,
        conflictWith: String?, currentPage: Int, readingPosition: String?,
    ): Boolean = withContext(Dispatchers.IO) {
        try {
            val result = handle?.updateDocumentFull(
                id, title, author, description, collectionId,
                isFavorite, isConflict, conflictWith, currentPage, readingPosition,
            ) ?: false
            if (result) refreshAll()
            result
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "updateDocumentFull failed", e); false
        }
    }
    suspend fun setReadingPosition(id: String, position: String): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.setReadingPosition(id, position) ?: false
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "setReadingPosition failed", e); false
        }
    }
    suspend fun setCurrentPage(id: String, page: Int): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.setCurrentPage(id, page) ?: false
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "setCurrentPage failed", e); false
        }
    }
    // -----------------------------------------------------------------------
    // Collections
    // -----------------------------------------------------------------------
    suspend fun addCollection(collection: Collection): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.addCollection(collection.toFfi())
            refreshAll(); true
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "addCollection failed", e); false
        }
    }
    suspend fun getCollection(id: String): Collection? = withContext(Dispatchers.IO) {
        handle?.getCollection(id)?.toUiModel()
    }
    suspend fun updateCollection(
        id: String, name: String, icon: String, sortOrder: Int, parentId: String?,
    ): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.updateCollection(id, name, icon, sortOrder, parentId) ?: false
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "updateCollection failed", e); false
        }
    }
    suspend fun deleteCollection(id: String): Boolean = withContext(Dispatchers.IO) {
        val deleted = handle?.deleteCollection(id) ?: false
        if (deleted) refreshAll()
        deleted
    }
    // -----------------------------------------------------------------------
    // Tags
    // -----------------------------------------------------------------------
    suspend fun addTag(tag: Tag): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.addTag(tag.toFfi())
            refreshAll(); true
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "addTag failed", e); false
        }
    }
    suspend fun updateTag(id: String, name: String, color: Long): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.updateTag(id, name, color) ?: false
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "updateTag failed", e); false
        }
    }
    suspend fun deleteTag(id: String): Boolean = withContext(Dispatchers.IO) {
        val deleted = handle?.deleteTag(id) ?: false
        if (deleted) refreshAll()
        deleted
    }
    suspend fun linkDocumentTag(documentId: String, tagId: String): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.linkDocumentTag(documentId, tagId)
            true
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "linkDocumentTag failed", e); false
        }
    }
    suspend fun unlinkDocumentTag(documentId: String, tagId: String): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.unlinkDocumentTag(documentId, tagId) ?: false
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "unlinkDocumentTag failed", e); false
        }
    }
    suspend fun getTagsForDocument(documentId: String): List<Tag> = withContext(Dispatchers.IO) {
        handle?.getTagsForDocument(documentId)?.map { it.toUiModel() } ?: emptyList()
    }
    suspend fun getDocumentsForTag(tagId: String): List<Document> = withContext(Dispatchers.IO) {
        handle?.getDocumentsForTag(tagId)?.map { it.toUiModel() } ?: emptyList()
    }
    // -----------------------------------------------------------------------
    // Search
    // -----------------------------------------------------------------------
    suspend fun searchDocuments(query: String): List<FtsResult> = withContext(Dispatchers.IO) {
        handle?.searchDocuments(query) ?: emptyList()
    }
    suspend fun searchDocumentsWithSnippet(query: String): List<FtsSnippetResult> = withContext(Dispatchers.IO) {
        handle?.searchDocumentsWithSnippet(query) ?: emptyList()
    }
    suspend fun searchDocumentsWithAllMatches(query: String): List<MultiMatchResult> = withContext(Dispatchers.IO) {
        handle?.searchDocumentsWithAllMatches(query) ?: emptyList()
    }
    suspend fun searchInDocument(documentId: String, query: String): List<FtsSnippetResult> = withContext(Dispatchers.IO) {
        handle?.searchInDocument(documentId, query) ?: emptyList()
    }
    suspend fun searchLibraryHits(query: String, limit: UInt = 100u): List<DocumentSearchHit> = withContext(Dispatchers.IO) {
        handle?.searchLibraryHits(query, limit) ?: emptyList()
    }
    suspend fun searchDocumentHits(documentId: String, query: String, limit: UInt = 100u): List<DocumentSearchHit> = withContext(Dispatchers.IO) {
        try {
            handle?.searchDocumentHits(documentId, query, limit) ?: emptyList()
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "searchDocumentHits failed for $documentId, query=$query", e)
            emptyList()
        }
    }
    suspend fun updateDocumentTextContent(id: String, textContent: String?): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.updateDocumentTextContent(id, textContent) ?: false
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "updateDocumentTextContent failed for $id", e); false
        }
    }

    /**
     * Re-extract text from stored EPUB files. Older imports may have empty
     * text_content (e.g. encoded spine hrefs that failed to resolve), which
     * leaves in-document search unable to find any text.
     */
    suspend fun reindexEpubTextContent(): Int = withContext(Dispatchers.IO) {
        var updated = 0
        for (doc in listDocuments()) {
            if (doc.mimeType != "application/epub+zip") continue
            val bytes = exportDocumentFile(doc.id) ?: continue
            val temp = File(context.cacheDir, "reindex_${doc.id}.epub")
            try {
                temp.writeBytes(bytes)
                val extracted = com.librecrate.app.reader.epub.EpubDocumentProcessor().process(temp, doc.mimeType)
                if (!extracted.textContent.isNullOrBlank() && updateDocumentTextContent(doc.id, extracted.textContent)) {
                    updated++
                }
            } catch (e: Exception) {
                ErrorLogger.logWarning(context, TAG, "reindexEpubTextContent failed for ${doc.id}", e)
            } finally {
                temp.delete()
            }
        }
        updated
    }

    suspend fun backfillSearchSegments(): UInt = withContext(Dispatchers.IO) {
        try {
            handle?.backfillSearchSegments() ?: 0u
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "backfillSearchSegments failed", e); 0u
        }
    }
    suspend fun rebuildFtsIndex(): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.rebuildFtsIndex()
            true
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "rebuildFtsIndex failed", e); false
        }
    }
    // -----------------------------------------------------------------------
    // Storage
    // -----------------------------------------------------------------------
    suspend fun importDocument(
        id: String, title: String, fileData: ByteArray,
        mimeType: String, author: String, description: String,
        textContent: String?,
    ): String? = withContext(Dispatchers.IO) {
        try {
            val result = handle?.importDocument(
                context.filesDir.absolutePath, id, title, fileData,
                mimeType, author, description, textContent,
            )
            refreshAll()
            result
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "importDocument failed", e); null
        }
    }

    suspend fun updateDocumentContent(
        id: String,
        fileData: ByteArray,
        textContent: String?,
        description: String? = null,
    ): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.updateDocumentContent(
                context.filesDir.absolutePath, id, fileData, textContent, description,
            ) ?: false
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "updateDocumentContent failed for $id", e); false
        }
    }
    suspend fun exportDocumentFile(id: String): ByteArray? = withContext(Dispatchers.IO) {
        try {
            handle?.exportDocumentFile(context.filesDir.absolutePath, id)
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "exportDocumentFile failed", e); null
        }
    }
    suspend fun deleteDocumentFull(id: String): Boolean = withContext(Dispatchers.IO) {
        try {
            val deleted = handle?.deleteDocumentFull(context.filesDir.absolutePath, id) ?: false
            if (deleted) refreshAll()
            deleted
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "deleteDocumentFull failed", e); false
        }
    }
    suspend fun storeThumbnail(id: String, data: ByteArray): Boolean = withContext(Dispatchers.IO) {
        try {
            handle?.storeThumbnail(context.filesDir.absolutePath, id, data)
            true
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "storeThumbnail failed", e); false
        }
    }
    suspend fun loadThumbnail(id: String): ByteArray? = withContext(Dispatchers.IO) {
        try {
            handle?.loadThumbnail(context.filesDir.absolutePath, id)
        } catch (e: Exception) {
            ErrorLogger.logException(context, TAG, "loadThumbnail failed", e); null
        }
    }
    // -----------------------------------------------------------------------
    // Schema version
    // -----------------------------------------------------------------------
    suspend fun getSchemaVersion(): Long = withContext(Dispatchers.IO) {
        handle?.getSchemaVersion() ?: 0
    }
    suspend fun setSchemaVersion(version: Long) = withContext(Dispatchers.IO) {
        handle?.setSchemaVersion(version)
    }
    // -----------------------------------------------------------------------
    // Import
    // -----------------------------------------------------------------------
    fun isOpen(): Boolean = handle != null
    suspend fun mergeBackup(backupData: ByteArray, backupPassword: String): MergeStats? =
        withContext(Dispatchers.IO) {
            try {
                val stats = handle?.mergeBackup(
                    context.filesDir.absolutePath,
                    backupData,
                    backupPassword,
                )
                if (stats != null) refreshAll()
                stats
            } catch (e: Exception) {
                ErrorLogger.logException(context, TAG, "mergeBackup failed", e); null
            }
        }
    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------
    private suspend fun refreshAll() {
        _documents.value = listDocuments()
        _collections.value = listCollectionsInternal()
        _tags.value = listTagsInternal()
    }
    private suspend fun listCollectionsInternal(): List<Collection> = withContext(Dispatchers.IO) {
        handle?.listCollections()?.map { it.toUiModel() } ?: emptyList()
    }
    private suspend fun listTagsInternal(): List<Tag> = withContext(Dispatchers.IO) {
        handle?.listTags()?.map { it.toUiModel() } ?: emptyList()
    }
    companion object {
        private const val TAG = "VaultRepository"
    }
}
// ---------------------------------------------------------------------------
// Mapping extensions between FFI types and UI models
// ---------------------------------------------------------------------------
fun DocumentRow.toUiModel() = Document(
    id = id,
    title = title,
    fileName = fileName,
    mimeType = mimeType,
    filePath = filePath,
    fileSize = fileSize,
    pageCount = pageCount,
    author = author,
    description = description,
    thumbnailPath = thumbnailPath,
    importedAt = importedAt,
    lastOpenedAt = lastOpenedAt,
    modifiedAt = modifiedAt,
    isFavorite = isFavorite,
    isArchived = isArchived,
    isConflict = isConflict,
    conflictWith = conflictWith,
    collectionId = collectionId,
    encryptionIv = encryptionIv,
    currentPage = currentPage,
    readingPosition = readingPosition,
    barcodeFormat = barcodeFormat,
    barcodeValue = barcodeValue,
    contentHash = contentHash,
)
fun Document.toFfi() = DocumentRow(
    id = id,
    title = title,
    fileName = fileName,
    mimeType = mimeType,
    filePath = filePath,
    fileSize = fileSize,
    pageCount = pageCount,
    author = author,
    description = description,
    thumbnailPath = thumbnailPath,
    importedAt = importedAt,
    lastOpenedAt = lastOpenedAt,
    modifiedAt = modifiedAt,
    isFavorite = isFavorite,
    isArchived = isArchived,
    isConflict = isConflict,
    conflictWith = conflictWith,
    collectionId = collectionId,
    encryptionIv = encryptionIv,
    currentPage = currentPage,
    readingPosition = readingPosition,
    barcodeFormat = barcodeFormat,
    barcodeValue = barcodeValue,
    contentHash = contentHash,
)
fun CollectionRow.toUiModel() = Collection(
    id = id,
    name = name,
    icon = icon,
    sortOrder = sortOrder,
    parentId = parentId,
)
fun Collection.toFfi() = CollectionRow(
    id = id,
    name = name,
    icon = icon,
    sortOrder = sortOrder,
    parentId = parentId,
)
fun TagRow.toUiModel() = Tag(
    id = id,
    name = name,
    color = color,
)
fun Tag.toFfi() = TagRow(
    id = id,
    name = name,
    color = color,
)
