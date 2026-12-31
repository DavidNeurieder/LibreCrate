package com.librecrate.app.ui.viewer
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.Fullscreen
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.outlined.Archive
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.FavoriteBorder
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.ui.unit.dp
import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.PageFitMode
import com.librecrate.app.data.PdfPreferences
import com.librecrate.app.data.PdfPreferencesStore
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.viewmodel.compose.viewModel
import com.librecrate.app.data.model.DocumentType
import com.librecrate.app.ui.common.EmptyState


@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ViewerScreen(
    documentId: String,
    isNewNote: Boolean = false,
    targetPage: Int = -1,
    onBack: () -> Unit,
    viewModel: ViewerViewModel = viewModel(),
    onDocumentNotFound: () -> Unit = {},
    onOpenNote: (String) -> Unit = {},
) {
    val document by viewModel.document.collectAsState()
    val decryptedFile by viewModel.decryptedFile.collectAsState()
    val isLoading by viewModel.isLoading.collectAsState()
    val error by viewModel.error.collectAsState()
    var showInfoDialog by remember { mutableStateOf(false) }
    var showDeleteDialog by remember { mutableStateOf(false) }
    var showRenameDialog by remember { mutableStateOf(false) }
    var renameText by remember { mutableStateOf("") }
    var showPdfSettingsDialog by remember { mutableStateOf(false) }
    var showSearchDialog by remember { mutableStateOf(false) }
    var isFullscreen by remember { mutableStateOf(false) }
    var inDocQuery by remember { mutableStateOf("") }
    val searchHits by viewModel.searchHits.collectAsState()
    val currentHitIndex by viewModel.currentHitIndex.collectAsState()
    var jumpPage by remember { mutableStateOf(targetPage) }
    val context = LocalContext.current
    val pdfPreferences = remember { mutableStateOf(PdfPreferencesStore.load(context)) }

    DisposableEffect(context) {
        val manager = (context.applicationContext as LibreCrateApplication).idleLockManager
        manager.setReading(true)
        onDispose { manager.setReading(false) }
    }
    ImmersiveWindowEffect(isFullscreen)
    BackHandler(enabled = isFullscreen) { isFullscreen = false }
    if (showInfoDialog && document != null) {
        val doc = document!!
        val dateFormat = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.getDefault())
        AlertDialog(
            onDismissRequest = { showInfoDialog = false },
            title = { Text("Document Info") },
            text = {
                Column {
                    InfoRow("Title", doc.title)
                    InfoRow("Type", doc.mimeType)
                    InfoRow("Size", formatFileSize(doc.fileSize))
                    InfoRow("Pages", doc.pageCount.toString())
                    InfoRow("Author", doc.author.ifEmpty { "—" })
                    InfoRow("Imported", dateFormat.format(Date(doc.importedAt)))
                    if (doc.lastOpenedAt > 0) {
                        InfoRow("Last opened", dateFormat.format(Date(doc.lastOpenedAt)))
                    }
                    doc.description.ifEmpty { null }?.let {
                        Spacer(Modifier.height(8.dp))
                        HorizontalDivider()
                        Spacer(Modifier.height(8.dp))
                        Text("Description", style = MaterialTheme.typography.labelMedium)
                        Text(it, style = MaterialTheme.typography.bodySmall)
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showInfoDialog = false }) {
                    Text("Close")
                }
            },
        )
    }
    if (showDeleteDialog && document != null) {
        AlertDialog(
            onDismissRequest = { showDeleteDialog = false },
            title = { Text("Delete document") },
            text = { Text("This action cannot be undone.") },
            confirmButton = {
                TextButton(onClick = {
                    showDeleteDialog = false
                    viewModel.deleteDocument()
                    onBack()
                }) {
                    Text("Delete", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { showDeleteDialog = false }) {
                    Text("Cancel")
                }
            },
        )
    }
    if (showSearchDialog && document != null) {
        AlertDialog(
            onDismissRequest = { showSearchDialog = false },
            title = { Text("Find in document") },
            text = {
                Column {
                    OutlinedTextField(
                        value = inDocQuery,
                        onValueChange = { inDocQuery = it },
                        label = { Text("Search text") },
                        singleLine = true,
                        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(
                            imeAction = androidx.compose.ui.text.input.ImeAction.Search,
                        ),
                        keyboardActions = androidx.compose.foundation.text.KeyboardActions(
                            onSearch = { viewModel.searchInDocument(inDocQuery) },
                            onDone = { viewModel.searchInDocument(inDocQuery) },
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    if (inDocQuery.length >= 2) {
                        val total = searchHits.size
                        val current = if (total == 0) 0 else currentHitIndex + 1
                        Text(
                            if (total == 0) "No matches" else "$current / $total matches",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Column(modifier = Modifier.heightIn(max = 320.dp).verticalScroll(rememberScrollState())) {
                        searchHits.forEachIndexed { index, hit ->
                            val selected = index == currentHitIndex
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        viewModel.selectHit(index)
                                        jumpPage = if (hit.pageNumber > 0) hit.pageNumber - 1 else 0
                                        showSearchDialog = false
                                    }
                                    .padding(vertical = 6.dp)
                            ) {
                                Text(
                                    text = hit.locationLabel,
                                    style = MaterialTheme.typography.labelMedium,
                                    color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                                )
                                Text(
                                    text = hit.snippet,
                                    style = MaterialTheme.typography.bodySmall,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            HorizontalDivider()
                        }
                    }
                }
            },
            confirmButton = {
                Row {
                    if (searchHits.isNotEmpty()) {
                        TextButton(onClick = {
                            val prev = (currentHitIndex - 1 + searchHits.size) % searchHits.size
                            viewModel.prevHit()
                            val hit = searchHits.getOrNull(prev)
                            if (hit != null) jumpPage = if (hit.pageNumber > 0) hit.pageNumber - 1 else 0
                        }) { Text("Prev") }
                        TextButton(onClick = {
                            val next = (currentHitIndex + 1) % searchHits.size
                            viewModel.nextHit()
                            val hit = searchHits.getOrNull(next)
                            if (hit != null) jumpPage = if (hit.pageNumber > 0) hit.pageNumber - 1 else 0
                        }) { Text("Next") }
                    }
                    TextButton(onClick = { viewModel.searchInDocument(inDocQuery) }) { Text("Search") }
                    TextButton(onClick = { showSearchDialog = false }) { Text("Close") }
                }
            },
        )
    }
    if (showRenameDialog && document != null) {
        AlertDialog(
            onDismissRequest = {
                showRenameDialog = false
                renameText = ""
            },
            title = { Text("Rename document") },
            text = {
                OutlinedTextField(
                    value = renameText,
                    onValueChange = { renameText = it },
                    label = { Text("Title") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val name = renameText.trim()
                        if (name.isNotEmpty()) {
                            viewModel.renameDocument(name)
                        }
                        showRenameDialog = false
                        renameText = ""
                    },
                ) {
                    Text("Save")
                }
            },
            dismissButton = {
                TextButton(
                    onClick = {
                        showRenameDialog = false
                        renameText = ""
                    },
                ) {
                    Text("Cancel")
                }
            },
        )
    }
    LaunchedEffect(documentId) {
        viewModel.loadDocument(documentId, isNewNote)
    }
    LaunchedEffect(error) {
        if (error == "Document not found") {
            onDocumentNotFound()
        }
    }
    if (showPdfSettingsDialog) {
        val currentPrefs = pdfPreferences.value
        AlertDialog(
            onDismissRequest = { showPdfSettingsDialog = false },
            title = { Text("PDF Settings") },
            text = {
                Column {
                    Text("Page fit mode",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Spacer(Modifier.height(4.dp))
                    PageFitMode.entries.forEach { mode ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    pdfPreferences.value = currentPrefs.copy(pageFitMode = mode)
                                }
                                .padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            RadioButton(
                                selected = currentPrefs.pageFitMode == mode,
                                onClick = {
                                    pdfPreferences.value = currentPrefs.copy(pageFitMode = mode)
                                },
                            )
                            Spacer(Modifier.width(8.dp))
                            Text(
                                text = when (mode) {
                                    PageFitMode.FIT_WIDTH -> "Fit width"
                                    PageFitMode.FIT_PAGE -> "Fit page"
                                    PageFitMode.ACTUAL_SIZE -> "Actual size"
                                },
                                style = MaterialTheme.typography.bodyMedium,
                            )
                        }
                    }
                    Spacer(Modifier.height(16.dp))
                    HorizontalDivider()
                    Spacer(Modifier.height(16.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Night mode",
                            style = MaterialTheme.typography.bodyMedium)
                        Switch(
                            checked = currentPrefs.nightMode,
                            onCheckedChange = {
                                pdfPreferences.value = currentPrefs.copy(nightMode = it)
                            },
                        )
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    PdfPreferencesStore.save(context, pdfPreferences.value)
                    showPdfSettingsDialog = false
                }) {
                    Text("Apply")
                }
            },
            dismissButton = {
                TextButton(onClick = { showPdfSettingsDialog = false }) {
                    Text("Cancel")
                }
            },
        )
    }
    var noteBackInterceptor by remember { mutableStateOf<(() -> Boolean)?>(null) }
    Scaffold(
        topBar = {
            if (!isFullscreen) {
                TopAppBar(
                    title = {
                        Text(
                            text = document?.title ?: "",
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    },
                    navigationIcon = {
                        IconButton(onClick = { if (noteBackInterceptor?.invoke() != true) onBack() }) {
                            Icon(
                                imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                                contentDescription = "Back",
                            )
                        }
                    },
                    actions = {
                        if (document != null) {
                            var showMore by remember { mutableStateOf(false) }
                            IconButton(onClick = { showMore = true }) {
                                Icon(
                                    imageVector = Icons.Default.MoreVert,
                                    contentDescription = "More options",
                                )
                            }
                            DropdownMenu(
                                expanded = showMore,
                                onDismissRequest = { showMore = false },
                            ) {
                                DropdownMenuItem(
                                    text = { Text("Info") },
                                    onClick = { showMore = false; showInfoDialog = true },
                                    leadingIcon = { Icon(Icons.Filled.Info, null) },
                                )
                                DropdownMenuItem(
                                    text = { Text("Find in document") },
                                    onClick = { showMore = false; showSearchDialog = true },
                                    leadingIcon = { Icon(Icons.Filled.Search, null) },
                                )
                                DropdownMenuItem(
                                    text = { Text("Rename") },
                                    onClick = {
                                        showMore = false
                                        renameText = document!!.title
                                        showRenameDialog = true
                                    },
                                    leadingIcon = { Icon(Icons.Outlined.Edit, null) },
                                )
                                DropdownMenuItem(
                                    text = {
                                        if (document!!.isFavorite) Text("Remove favorite")
                                        else Text("Add favorite")
                                    },
                                    onClick = { showMore = false; viewModel.toggleFavorite() },
                                    leadingIcon = {
                                        Icon(
                                            if (document!!.isFavorite) Icons.Filled.Favorite
                                            else Icons.Outlined.FavoriteBorder,
                                            null,
                                        )
                                    },
                                )
                                DropdownMenuItem(
                                    text = { Text(if (document!!.isArchived) "Unarchive" else "Archive") },
                                    onClick = { showMore = false; viewModel.toggleArchive() },
                                    leadingIcon = { Icon(Icons.Outlined.Archive, null) },
                                )
                                DropdownMenuItem(
                                    text = { Text("Delete") },
                                    onClick = { showMore = false; showDeleteDialog = true },
                                    leadingIcon = { Icon(Icons.Filled.Delete, null) },
                                )
                                if (viewModel.getDocumentType() == DocumentType.PDF) {
                                    DropdownMenuItem(
                                        text = { Text("PDF Settings") },
                                        onClick = {
                                            showMore = false
                                            showPdfSettingsDialog = true
                                        },
                                        leadingIcon = { Icon(Icons.Filled.Settings, null) },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Fullscreen") },
                                        onClick = {
                                            showMore = false
                                            isFullscreen = true
                                        },
                                        leadingIcon = { Icon(Icons.Filled.Fullscreen, null) },
                                    )
                                }
                            }
                        }
                    },
                    colors = TopAppBarDefaults.topAppBarColors(
                        containerColor = MaterialTheme.colorScheme.surface,
                    ),
                )
            }
        },
    ) { paddingValues ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(if (isFullscreen) PaddingValues(0.dp) else paddingValues),
        ) {
            when {
                isLoading -> {
                    Box(
                        modifier = Modifier.fillMaxSize(),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator()
                    }
                }
                error != null -> {
                    EmptyState(
                        icon = Icons.Filled.Info,
                        title = "Error",
                        subtitle = error,
                    )
                }
                document != null && decryptedFile != null -> {
                    val doc = document!!
                    val file = decryptedFile!!
                    when (viewModel.getDocumentType()) {
                        DocumentType.PDF -> androidx.compose.runtime.key(jumpPage, inDocQuery) {
                            PdfViewer(
                                file = file,
                                document = doc,
                                initialPage = if (jumpPage >= 0) jumpPage else doc.currentPage,
                                onPageChanged = viewModel::saveReadingPosition,
                                pdfPreferences = pdfPreferences.value,
                                highlightQuery = inDocQuery,
                                highlightPage = if (jumpPage >= 0) jumpPage + 1 else -1,
                                isFullscreen = isFullscreen,
                                onToggleFullscreen = { isFullscreen = !isFullscreen },
                            )
                        }
                        DocumentType.EPUB -> {
                            LaunchedEffect(file) {
                                val path = file.absolutePath
                                // Hand off the temp file to the activity; avoid deleting it
                                // during the navigation/pop race.
                                viewModel.releaseDecryptedFile()
                                EpubReaderActivity.start(
                                    context = context,
                                    decryptedFilePath = path,
                                    documentId = doc.id,
                                    targetSection = if (jumpPage >= 0) jumpPage else null,
                                    initialFullscreen = isFullscreen,
                                )
                                onBack()
                            }
                        }
                        DocumentType.PKPASS -> PkPassViewer(file = file)
                        DocumentType.CBZ -> ComicViewer(
                            file = file,
                            initialPage = doc.currentPage,
                            onPageChanged = viewModel::saveReadingPosition,
                        )
                        DocumentType.NOTE -> NoteEditor(
                            document = doc,
                            filePath = file.absolutePath,
                            onOpenNote = onOpenNote,
                            onBack = onBack,
                            onRegisterBackInterceptor = { noteBackInterceptor = it },
                        )
                        DocumentType.IMAGE -> ImageViewer(file = file, document = doc)
                        DocumentType.UNKNOWN -> EmptyState(
                            icon = Icons.Filled.Info,
                            title = "Unsupported format",
                            subtitle = "This file format cannot be viewed.",
                        )
                    }
                }
            }
        }
    }
}
@Composable
private fun InfoRow(label: String, value: String) {
    Column(modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.clearAndSetSemantics { },
        )
    }
}
private fun formatFileSize(bytes: Long): String {
    return when {
        bytes < 1024 -> "$bytes B"
        bytes < 1024 * 1024 -> "${bytes / 1024} KB"
        else -> "%.1f MB".format(bytes.toDouble() / (1024 * 1024))
    }
}
