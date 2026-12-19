package com.librecrate.app.ui.viewer
import android.content.Intent
import android.view.View
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.FormatListBulleted
import androidx.compose.material.icons.filled.FormatBold
import androidx.compose.material.icons.filled.FormatItalic
import androidx.compose.material.icons.filled.CheckBox
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.Title
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.TextButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.model.Document
import com.librecrate.app.util.ErrorLogger
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.commonmark.node.Node
import org.commonmark.parser.Parser
import org.commonmark.renderer.html.HtmlRenderer
import java.io.File
import uniffi.vault_native.NoteLinkRow
import uniffi.vault_native.NoteTaskRow

private enum class SaveState { Idle, Dirty, Saving, Saved, Error }
private enum class EditorMode { Edit, Split, Preview }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NoteEditor(
    document: Document,
    filePath: String,
    onOpenNote: (String) -> Unit = {},
    onBack: () -> Unit = {},
    onRegisterBackInterceptor: (((() -> Boolean)?) -> Unit)? = null,
) {
    val context = LocalContext.current
    val app = context.applicationContext as LibreCrateApplication
    val vault = app.vaultRepository
    val parser = remember { Parser.builder().build() }
    val htmlRenderer = remember { HtmlRenderer.builder().build() }
    var editor by remember(document.id) { mutableStateOf(TextFieldValue("")) }
    var loaded by remember(document.id) { mutableStateOf(false) }
    var lastSavedText by remember(document.id) { mutableStateOf("") }
    var saveJob by remember { mutableStateOf<Job?>(null) }
    var saveState by remember(document.id) { mutableStateOf(SaveState.Idle) }
    val scope = rememberCoroutineScope()

    // Undo/redo history: undoStack holds text versions that can be stepped
    // back to; redoStack holds versions to step forward to again.
    val undoStack = remember { mutableStateListOf<String>() }
    val redoStack = remember { mutableStateListOf<String>() }
    var committedHistory by remember { mutableStateOf<String?>(null) }
    var applyingHistory by remember { mutableStateOf(false) }
    var showFindReplace by remember(document.id) { mutableStateOf(false) }
    var showTemplates by remember(document.id) { mutableStateOf(false) }
    var showHistory by remember(document.id) { mutableStateOf(false) }
    var revisions by remember { mutableStateOf<List<uniffi.vault_native.NoteRevisionRow>>(emptyList()) }
    var findQuery by remember { mutableStateOf("") }
    var replaceQuery by remember { mutableStateOf("") }
    var findIndex by remember { mutableStateOf(0) }
    var pendingDraft by remember(document.id) { mutableStateOf<String?>(null) }
    var showLeaveDialog by remember(document.id) { mutableStateOf(false) }
    val isDirty = loaded && editor.text != lastSavedText
    BackHandler(enabled = isDirty) { showLeaveDialog = true }
    val interceptBack: () -> Boolean = { if (isDirty) { showLeaveDialog = true; true } else false }
    LaunchedEffect(isDirty, showLeaveDialog) { onRegisterBackInterceptor?.invoke(interceptBack) }
    DisposableEffect(Unit) { onDispose { onRegisterBackInterceptor?.invoke(null) } }

    LaunchedEffect(document.id, filePath) {
        val content = withContext(Dispatchers.IO) {
            try {
                File(filePath).readText()
            } catch (e: Exception) {
                ErrorLogger.logWarning(context, "NoteEditor", "Failed to read note file", e)
                vault.exportDocumentFile(document.id)?.decodeToString() ?: ""
            }
        }
        val draft = withContext(Dispatchers.IO) {
            vault.getNoteDraft(document.id) ?: readDraftFile(context, document.id)
        }
        editor = TextFieldValue(content, TextRange(content.length))
        lastSavedText = content
        loaded = true
        saveState = SaveState.Idle
        if (draft != null && draft != content && draft.isNotBlank()) {
            pendingDraft = draft
        }
    }

    fun saveNow(text: String, showSaved: Boolean = true) {
        saveJob?.cancel()
        if (!loaded || text == lastSavedText) {
            if (showSaved && saveState == SaveState.Dirty) saveState = SaveState.Saved
            return
        }
        saveState = SaveState.Saving
        saveJob = scope.launch {
            val ok = withContext(Dispatchers.IO) {
                vault.updateDocumentContent(
                    id = document.id,
                    fileData = text.toByteArray(),
                    textContent = text,
                    description = text.take(200),
                )
            }
            if (ok) {
                lastSavedText = text
                saveState = SaveState.Saved
                withContext(Dispatchers.IO) { deleteDraft(context, document.id) }
                vault.saveNoteRevision(document.id, text)
            } else {
                saveState = SaveState.Error
            }
        }
    }

    // Record undo history: every new text version becomes undoable.
    LaunchedEffect(editor.text) {
        if (!applyingHistory && editor.text != committedHistory) {
            val prev = committedHistory
            if (prev != null) undoStack.add(prev)
            redoStack.clear()
            committedHistory = editor.text
        }
    }

    fun undo() {
        if (undoStack.isEmpty()) return
        val prev = undoStack.removeAt(undoStack.lastIndex)
        redoStack.add(editor.text)
        applyingHistory = true
        editor = TextFieldValue(prev, TextRange(prev.length))
        applyingHistory = false
        committedHistory = prev
    }

    fun redo() {
        if (redoStack.isEmpty()) return
        val next = redoStack.removeAt(redoStack.lastIndex)
        undoStack.add(editor.text)
        applyingHistory = true
        editor = TextFieldValue(next, TextRange(next.length))
        applyingHistory = false
        committedHistory = next
    }

    // Autosave after edits.
    LaunchedEffect(editor.text, loaded) {
        if (!loaded) return@LaunchedEffect
        if (editor.text == lastSavedText) {
            if (saveState != SaveState.Saving) saveState = SaveState.Saved
            withContext(Dispatchers.IO) { deleteDraft(context, document.id) }
            return@LaunchedEffect
        }
        saveState = SaveState.Dirty
        withContext(Dispatchers.IO) { saveDraft(context, document.id, editor.text) }
        saveJob?.cancel()
        saveJob = launch {
            delay(1000L)
            val text = editor.text
            if (text == lastSavedText) return@launch
            saveState = SaveState.Saving
            val ok = withContext(Dispatchers.IO) {
                vault.updateDocumentContent(
                    id = document.id,
                    fileData = text.toByteArray(),
                    textContent = text,
                    description = text.take(200),
                )
            }
            if (ok) {
                lastSavedText = text
                saveState = SaveState.Saved
                withContext(Dispatchers.IO) { deleteDraft(context, document.id) }
            } else {
                saveState = SaveState.Error
            }
        }
    }

    // Best-effort flush when leaving the editor or app goes to background.
    val latestEditor by rememberUpdatedState(editor)
    val latestLoaded by rememberUpdatedState(loaded)
    val latestSaved by rememberUpdatedState(lastSavedText)
    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(document.id, lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_PAUSE || event == Lifecycle.Event.ON_STOP) {
                val text = latestEditor.text
                if (latestLoaded && text != latestSaved) {
                    kotlinx.coroutines.CoroutineScope(Dispatchers.IO).launch {
                        try {
                            vault.updateDocumentContent(
                                id = document.id,
                                fileData = text.toByteArray(),
                                textContent = text,
                                description = text.take(200),
                            )
                        } catch (_: CancellationException) {
                        } catch (e: Exception) {
                            ErrorLogger.logWarning(context, "NoteEditor", "Flush save failed", e)
                        }
                    }
                }
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
            val text = latestEditor.text
            if (latestLoaded && text != latestSaved) {
                kotlinx.coroutines.CoroutineScope(Dispatchers.IO).launch {
                    try {
                        vault.updateDocumentContent(
                            id = document.id,
                            fileData = text.toByteArray(),
                            textContent = text,
                            description = text.take(200),
                        )
                    } catch (_: CancellationException) {
                    } catch (e: Exception) {
                        ErrorLogger.logWarning(context, "NoteEditor", "Flush save failed", e)
                    }
                }
            }
        }
    }

    val isWideScreen = androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp >= 840
    var mode by remember(document.id) { mutableStateOf(EditorMode.Edit) }
    var showLinks by remember(document.id) { mutableStateOf(false) }
    var outgoingLinks by remember { mutableStateOf<List<NoteLinkRow>>(emptyList()) }
    var backlinks by remember { mutableStateOf<List<NoteLinkRow>>(emptyList()) }
    var noteTasks by remember { mutableStateOf<List<NoteTaskRow>>(emptyList()) }
    var noteTitles by remember(document.id) { mutableStateOf<List<Document>>(emptyList()) }
    val wikiQuery = remember(editor.text, editor.selection) { currentWikiQuery(editor.text, editor.selection) }
    val wikiSuggestions = remember(wikiQuery, noteTitles, document.id) {
        val q = wikiQuery ?: return@remember emptyList()
        noteTitles
            .asSequence()
            .filter { it.id != document.id }
            .filter { q.isBlank() || it.title.contains(q, ignoreCase = true) }
            .take(6)
            .toList()
    }
    var focusMode by remember(document.id) { mutableStateOf(false) }
    var fontScale by remember(document.id) { mutableStateOf(1.0f) }

    LaunchedEffect(wikiQuery != null) {
        if (wikiQuery != null && noteTitles.isEmpty()) {
            noteTitles = withContext(Dispatchers.IO) { vault.listDocuments() }
        }
    }

    fun toggleTask(task: NoteTaskRow) {
        scope.launch {
            val ok = vault.toggleNoteTask(document.id, task.lineNo)
            if (ok) {
                noteTasks = vault.listNoteTasks(document.id)
                // Keep the editor text in sync when the editor has not
                // diverged from the saved state.
                val newText = vault.exportDocumentFile(document.id)?.decodeToString()
                if (newText != null && editor.text == lastSavedText) {
                    editor = TextFieldValue(newText, TextRange(newText.length))
                    lastSavedText = newText
                }
            }
        }
    }

    fun shareNote() {
        val share = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, editor.text)
        }
        context.startActivity(Intent.createChooser(share, "Share note"))
    }

    fun createNoteFromLink(title: String) {
        scope.launch {
            val existing = withContext(Dispatchers.IO) {
                vault.listDocuments().firstOrNull { it.title == title }
            }
            if (existing != null) {
                onOpenNote(existing.id)
                return@launch
            }
            val id = java.util.UUID.randomUUID().toString()
            val content = "# $title\n"
            val newId = withContext(Dispatchers.IO) {
                vault.importDocument(
                    id = id,
                    title = title,
                    fileData = content.toByteArray(),
                    mimeType = "text/markdown",
                    author = "",
                    description = title,
                    textContent = content,
                )
            }
            if (newId != null) onOpenNote(newId)
        }
    }

    if (showLeaveDialog) {
        AlertDialog(
            onDismissRequest = { showLeaveDialog = false },
            title = { Text("Unsaved changes") },
            text = { Text("You have unsaved changes. Save before leaving?") },
            confirmButton = {
                TextButton(onClick = {
                    showLeaveDialog = false
                    val text = editor.text
                    scope.launch {
                        if (loaded && text != lastSavedText) {
                            val ok = withContext(Dispatchers.IO) {
                                vault.updateDocumentContent(
                                    id = document.id,
                                    fileData = text.toByteArray(),
                                    textContent = text,
                                    description = text.take(200),
                                )
                            }
                            if (ok) {
                                lastSavedText = text
                                withContext(Dispatchers.IO) { deleteDraft(context, document.id) }
                            }
                        }
                        onBack()
                    }
                }) { Text("Save and leave") }
            },
            dismissButton = {
                Row {
                    TextButton(onClick = {
                        showLeaveDialog = false
                        scope.launch { withContext(Dispatchers.IO) { deleteDraft(context, document.id) } }
                        onBack()
                    }) { Text("Discard") }
                    TextButton(onClick = { showLeaveDialog = false }) { Text("Cancel") }
                }
            },
        )
    }

    Column(modifier = Modifier.fillMaxSize().imePadding()) {
        if (!focusMode && mode != EditorMode.Preview) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 4.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                FormatToolbarButton(icon = Icons.Filled.FormatBold, contentDescription = "Bold") {
                    editor = editor.insertAround("**", "**", "bold")
                }
                FormatToolbarButton(icon = Icons.Filled.FormatItalic, contentDescription = "Italic") {
                    editor = editor.insertAround("*", "*", "italic")
                }
                FormatToolbarButton(icon = Icons.Filled.Title, contentDescription = "Heading") {
                    editor = editor.insertLinePrefix("# ")
                }
                FormatToolbarButton(icon = Icons.AutoMirrored.Filled.FormatListBulleted, contentDescription = "Bullet list") {
                    editor = editor.insertLinePrefix("- ")
                }
                FormatToolbarButton(icon = Icons.Filled.CheckBox, contentDescription = "Checklist") {
                    editor = editor.insertLinePrefix("- [ ] ")
                }
                FormatToolbarButton(icon = Icons.Filled.Link, contentDescription = "Wiki link") {
                    editor = editor.insertAround("[[", "]]", "note")
                }
                ModeButton("A${if (fontScale >= 1.2f) "+" else ""}", fontScale != 1.0f) {
                    fontScale = when {
                        fontScale < 1.0f -> 1.0f
                        fontScale < 1.2f -> 1.2f
                        fontScale < 1.4f -> 1.4f
                        else -> 0.9f
                    }
                }
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (!focusMode) {
                if (isWideScreen) {
                    ModeButton("Split", mode == EditorMode.Split) {
                        mode = if (mode == EditorMode.Split) EditorMode.Edit else EditorMode.Split
                    }
                }
                ModeButton(if (mode == EditorMode.Preview) "Edit" else "Preview", mode == EditorMode.Preview) {
                    mode = if (mode == EditorMode.Preview) EditorMode.Edit else EditorMode.Preview
                }
                ModeButton("Tpl", showTemplates) { showTemplates = !showTemplates }
                ModeButton("Hist", showHistory) {
                    showHistory = !showHistory
                    if (showHistory) {
                        scope.launch { revisions = vault.listNoteRevisions(document.id) }
                    }
                }
                ModeButton("Find", showFindReplace) { showFindReplace = !showFindReplace }
                ModeButton("Links", showLinks) {
                    showLinks = !showLinks
                    if (showLinks) {
                        scope.launch {
                            outgoingLinks = vault.listNoteOutgoingLinks(document.id)
                            backlinks = vault.listNoteBacklinks(document.id)
                            noteTasks = vault.listNoteTasks(document.id)
                            if (noteTitles.isEmpty()) noteTitles = vault.listDocuments()
                        }
                    }
                }
                ModeButton("Share", false) { shareNote() }
            }
            Spacer(Modifier.weight(1f))
            Text(
                when (saveState) {
                    SaveState.Saving -> "Saving…"
                    SaveState.Error -> "Save failed"
                    SaveState.Dirty -> "Unsaved"
                    else -> "Saved"
                },
                style = MaterialTheme.typography.labelSmall,
                color = if (saveState == SaveState.Error) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = if (saveState == SaveState.Error) Modifier.clickable { saveNow(editor.text) } else Modifier,
            )
            ModeButton(if (focusMode) "Exit focus" else "Focus", focusMode) { focusMode = !focusMode }
        }
        HorizontalDivider()
        if (showFindReplace) {
            val matches = if (findQuery.isBlank()) emptyList() else {
                val out = mutableListOf<Int>()
                var idx = editor.text.indexOf(findQuery)
                while (idx >= 0) { out.add(idx); idx = editor.text.indexOf(findQuery, idx + findQuery.length.coerceAtLeast(1)) }
                out
            }
            val safeIndex = if (matches.isEmpty()) 0 else findIndex.coerceIn(0, matches.lastIndex)
            Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = findQuery,
                        onValueChange = { findQuery = it; findIndex = 0 },
                        label = { Text("Find") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    Text("${if (matches.isEmpty()) 0 else safeIndex + 1}/${matches.size}", style = MaterialTheme.typography.labelSmall)
                    TextButton(onClick = {
                        if (matches.isNotEmpty()) {
                            val next = (safeIndex - 1 + matches.size) % matches.size
                            findIndex = next
                            val start = matches[next]
                            editor = editor.copy(selection = TextRange(start, start + findQuery.length))
                        }
                    }) { Text("Prev") }
                    TextButton(onClick = {
                        if (matches.isNotEmpty()) {
                            val next = (safeIndex + 1) % matches.size
                            findIndex = next
                            val start = matches[next]
                            editor = editor.copy(selection = TextRange(start, start + findQuery.length))
                        }
                    }) { Text("Next") }
                    TextButton(onClick = { showFindReplace = false }) { Text("Close") }
                }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = replaceQuery,
                        onValueChange = { replaceQuery = it },
                        label = { Text("Replace") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(onClick = {
                        if (matches.isNotEmpty() && findQuery.isNotEmpty()) {
                            val start = matches[safeIndex]
                            val newText = editor.text.substring(0, start) + replaceQuery + editor.text.substring(start + findQuery.length)
                            editor = TextFieldValue(newText, TextRange(start + replaceQuery.length))
                        }
                    }) { Text("Replace") }
                    TextButton(onClick = {
                        if (findQuery.isNotEmpty()) {
                            val newText = editor.text.replace(findQuery, replaceQuery)
                            if (newText != editor.text) editor = TextFieldValue(newText, TextRange(newText.length))
                        }
                    }) { Text("All") }
                }
            }
            HorizontalDivider()
        }
        if (showLinks) {
            ModalBottomSheet(
                onDismissRequest = { showLinks = false },
                sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            ) {
                Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
                    Text("Links & tasks", style = MaterialTheme.typography.titleMedium)
                    Spacer(Modifier.size(8.dp))
                    Text("Outgoing", style = MaterialTheme.typography.labelLarge)
                    if (outgoingLinks.isEmpty()) Text("No outgoing links", style = MaterialTheme.typography.bodySmall)
                    outgoingLinks.forEach { link ->
                        val targetId = link.targetNoteId
                        val label = if (targetId == null) "${link.linkText} (unresolved)" else "${link.linkText} → ${link.targetTitle}"
                        val onClick = if (targetId == null) { { createNoteFromLink(link.targetTitle); showLinks = false } } else { { showLinks = false; onOpenNote(targetId) } }
                        SimpleTextRow(label, onClick)
                    }
                    Spacer(Modifier.size(12.dp))
                    Text("Backlinks", style = MaterialTheme.typography.labelLarge)
                    if (backlinks.isEmpty()) Text("No backlinks", style = MaterialTheme.typography.bodySmall)
                    backlinks.forEach { link ->
                        val title = noteTitles.firstOrNull { it.id == link.sourceNoteId }?.title?.ifBlank { link.sourceNoteId } ?: link.sourceNoteId
                        SimpleTextRow(title, { showLinks = false; onOpenNote(link.sourceNoteId) })
                    }
                    Spacer(Modifier.size(12.dp))
                    Text("Tasks", style = MaterialTheme.typography.labelLarge)
                    if (noteTasks.isEmpty()) Text("No tasks", style = MaterialTheme.typography.bodySmall)
                    noteTasks.forEach { task ->
                        val label = (if (task.isCompleted) "☑ " else "☐ ") + task.text
                        SimpleTextRow(label, { toggleTask(task) })
                    }
                    Spacer(Modifier.size(16.dp))
                }
            }
        }
        if (wikiQuery != null && mode != EditorMode.Preview) {
            val q = wikiQuery
            Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp)) {
                Text("Link to note", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
                wikiSuggestions.forEach { doc ->
                    Text(
                        text = doc.title.ifBlank { "(untitled)" },
                        style = MaterialTheme.typography.bodySmall,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { editor = editor.insertWikiSuggestion(doc.title) }
                            .padding(vertical = 6.dp),
                    )
                }
                val exact = wikiSuggestions.any { it.title.equals(q, ignoreCase = true) }
                if (q.isNotBlank() && !exact) {
                    Text(
                        text = "Create \"$q\"",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.primary,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                val title = q.trim()
                                editor = editor.insertWikiSuggestion(title)
                                scope.launch {
                                    val existing = withContext(Dispatchers.IO) {
                                        vault.listDocuments().firstOrNull { it.title == title }
                                    }
                                    if (existing == null) {
                                        val id = java.util.UUID.randomUUID().toString()
                                        val content = "# $title\n"
                                        withContext(Dispatchers.IO) {
                                            vault.importDocument(
                                                id = id,
                                                title = title,
                                                fileData = content.toByteArray(),
                                                mimeType = "text/markdown",
                                                author = "",
                                                description = title,
                                                textContent = content,
                                            )
                                        }
                                        noteTitles = withContext(Dispatchers.IO) { vault.listDocuments() }
                                    }
                                }
                            }
                            .padding(vertical = 6.dp),
                    )
                }
                if (wikiSuggestions.isEmpty() && q.isBlank()) {
                    Text("Type a note title…", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            HorizontalDivider()
        }
        if (mode != EditorMode.Preview) {
            OutlinedTextField(
                value = editor,
                onValueChange = { editor = it },
                modifier = Modifier.fillMaxWidth().weight(if (mode == EditorMode.Split) 0.5f else 1f).padding(8.dp),
                textStyle = MaterialTheme.typography.bodyMedium.copy(
                    fontFamily = FontFamily.Monospace,
                    fontSize = MaterialTheme.typography.bodyMedium.fontSize * fontScale,
                    lineHeight = MaterialTheme.typography.bodyMedium.lineHeight * fontScale,
                ),
                colors = OutlinedTextFieldDefaults.colors(
                    unfocusedBorderColor = MaterialTheme.colorScheme.outline.copy(alpha = 0.3f),
                ),
            )
        }
        if (mode == EditorMode.Split) HorizontalDivider()
        if (mode != EditorMode.Edit) {
            Box(modifier = Modifier.fillMaxWidth().weight(if (mode == EditorMode.Split) 0.5f else 1f).padding(8.dp)) {
                val html = remember(editor.text, parser, htmlRenderer) {
                    try {
                        val node: Node = parser.parse(editor.text)
                        htmlRenderer.render(node)
                    } catch (e: Exception) {
                        ErrorLogger.logWarning(context, "NoteEditor", "Preview render failed", e)
                        "<p>Preview error</p>"
                    }
                }
                AndroidView(
                    factory = { ctx ->
                        WebView(ctx).apply {
                            settings.javaScriptEnabled = false
                            settings.loadWithOverviewMode = true
                            settings.useWideViewPort = true
                            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                            webViewClient = object : WebViewClient() {
                                override fun shouldOverrideUrlLoading(view: WebView, request: android.webkit.WebResourceRequest): Boolean = true
                                @Deprecated("Deprecated in Java")
                                override fun shouldOverrideUrlLoading(view: WebView, url: String): Boolean = true
                            }
                        }
                    },
                    update = { webView ->
                        val styledHtml = """
                            <html><head><meta name="viewport" content="width=device-width, initial-scale=1.0">
                            <style>body { font-family: sans-serif; padding: 8px; line-height: 1.6; } img { max-width: 100%; } pre { background: #f0f0f0; padding: 8px; overflow-x: auto; } code { background: #f0f0f0; padding: 2px 4px; }</style>
                            </head><body>$html</body></html>
                        """.trimIndent()
                        webView.loadDataWithBaseURL("https://librecrate.local/", styledHtml, "text/html", "UTF-8", null)
                    },
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }
    }

    if (showTemplates) {
        AlertDialog(
            onDismissRequest = { showTemplates = false },
            title = { Text("Insert template") },
            text = {
                Column {
                    NOTE_TEMPLATES.forEach { (name, content) ->
                        TextButton(onClick = {
                            val newText = if (editor.text.isBlank()) content else editor.text + "\n\n" + content
                            editor = TextFieldValue(newText, TextRange(newText.length))
                            showTemplates = false
                        }) { Text(name) }
                    }
                }
            },
            confirmButton = {},
            dismissButton = { TextButton(onClick = { showTemplates = false }) { Text("Cancel") } },
        )
    }

    if (showHistory) {
        AlertDialog(
            onDismissRequest = { showHistory = false },
            title = { Text("Revision history") },
            text = {
                Column {
                    TextButton(onClick = {
                        scope.launch {
                            vault.saveNoteRevision(document.id, editor.text)
                            revisions = vault.listNoteRevisions(document.id)
                        }
                    }) { Text("Save snapshot now") }
                    if (revisions.isEmpty()) {
                        Text("No snapshots yet.", style = MaterialTheme.typography.bodySmall)
                    } else {
                        revisions.forEach { rev ->
                            val whenText = java.text.DateFormat.getDateTimeInstance().format(java.util.Date(rev.createdAt))
                            TextButton(onClick = {
                                editor = TextFieldValue(rev.content, TextRange(rev.content.length))
                                showHistory = false
                            }) { Text(whenText) }
                        }
                    }
                }
            },
            confirmButton = {},
            dismissButton = { TextButton(onClick = { showHistory = false }) { Text("Close") } },
        )
    }

    val draft = pendingDraft
    if (draft != null) {
        AlertDialog(
            onDismissRequest = {
                pendingDraft = null
                scope.launch { withContext(Dispatchers.IO) { deleteDraft(context, document.id) } }
            },
            title = { Text("Recover unsaved draft?") },
            text = { Text("An unsaved draft was found for this note. Restore it?") },
            confirmButton = {
                TextButton(onClick = {
                    editor = TextFieldValue(draft, TextRange(draft.length))
                    pendingDraft = null
                }) { Text("Restore") }
            },
            dismissButton = {
                TextButton(onClick = {
                    pendingDraft = null
                    scope.launch { withContext(Dispatchers.IO) { deleteDraft(context, document.id) } }
                }) { Text("Discard") }
            },
        )
    }
}

private fun draftFile(context: android.content.Context, docId: String): File {
    val dir = File(context.filesDir, "note_drafts")
    if (!dir.exists()) dir.mkdirs()
    return File(dir, "$docId.txt")
}

private fun readDraftFile(context: android.content.Context, docId: String): String? {
    return try {
        val f = draftFile(context, docId)
        if (f.exists()) f.readText() else null
    } catch (_: Exception) {
        null
    }
}

private fun saveDraft(context: android.content.Context, docId: String, text: String) {
    val app = context.applicationContext as LibreCrateApplication
    CoroutineScope(Dispatchers.IO + SupervisorJob()).launch {
        val ok = app.vaultRepository.saveNoteDraft(docId, text)
        if (!ok) {
            ErrorLogger.logWarning(context, "NoteEditor", "Encrypted draft save failed for $docId (vault may be locked)")
        }
    }
}

private fun deleteDraft(context: android.content.Context, docId: String) {
    val app = context.applicationContext as LibreCrateApplication
    CoroutineScope(Dispatchers.IO + SupervisorJob()).launch {
        app.vaultRepository.deleteNoteDraft(docId)
    }
    // Clean up legacy plaintext draft file if present.
    try {
        val f = draftFile(context, docId)
        if (f.exists()) f.delete()
    } catch (_: Exception) {
    }
}

private val NOTE_TEMPLATES = listOf(
    "Meeting notes" to "# Meeting notes\n\nDate: \nAttendees: \n\n## Agenda\n- \n\n## Notes\n\n## Action items\n- [ ] \n",
    "Project note" to "# Project\n\n## Goal\n\n## Status\n\n## Next steps\n- [ ] \n",
    "Daily note" to "# Daily note\n\n## Priorities\n- [ ] \n\n## Notes\n\n## Done\n- [ ] \n",
    "Checklist" to "# Checklist\n\n- [ ] \n- [ ] \n- [ ] \n",
)

private fun SaveState.label(): String = when (this) {
    SaveState.Idle -> "Loaded"
    SaveState.Dirty -> "Edited"
    SaveState.Saving -> "Saving"
    SaveState.Saved -> "Saved"
    SaveState.Error -> "Save failed"
}

@Composable
private fun SimpleTextRow(text: String, onClick: () -> Unit) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodySmall,
        modifier = Modifier.clickable { onClick() }.padding(vertical = 2.dp),
    )
}

@Composable
private fun ModeButton(label: String, selected: Boolean, onClick: () -> Unit) {
    androidx.compose.material3.TextButton(onClick = onClick) {
        Text(
            label,
            color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun FormatToolbarButton(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
) {
    IconButton(onClick = onClick) {
        Icon(imageVector = icon, contentDescription = contentDescription, modifier = Modifier.size(20.dp))
    }
}

private fun TextFieldValue.insertAround(prefix: String, suffix: String, placeholder: String): TextFieldValue {
    val start = selection.min.coerceIn(0, text.length)
    val end = selection.max.coerceIn(0, text.length)
    val selected = text.substring(start, end).ifEmpty { placeholder }
    val newText = text.substring(0, start) + prefix + selected + suffix + text.substring(end)
    val cursor = start + prefix.length + selected.length
    return copy(text = newText, selection = TextRange(cursor))
}

private fun TextFieldValue.insertLinePrefix(prefix: String): TextFieldValue {
    val start = selection.min.coerceIn(0, text.length)
    val end = selection.max.coerceIn(0, text.length)
    val lineStart = text.lastIndexOf('\n', (start - 1).coerceAtLeast(0)).let { if (it == -1) 0 else it + 1 }
    val selected = text.substring(lineStart, end)
    val transformed = selected.split('\n').joinToString("\n") { line ->
        if (line.startsWith(prefix)) line else prefix + line
    }
    val newText = text.substring(0, lineStart) + transformed + text.substring(end)
    val cursor = lineStart + transformed.length
    return copy(text = newText, selection = TextRange(cursor))
}

private fun currentWikiQuery(text: String, selection: TextRange): String? {
    val cursor = selection.min.coerceIn(0, text.length)
    if (cursor != selection.max.coerceIn(0, text.length)) return null
    val before = text.substring(0, cursor)
    val start = before.lastIndexOf("[[")
    if (start == -1) return null
    val afterStart = before.substring(start + 2)
    if (afterStart.contains("]]") || afterStart.contains('\n')) return null
    // avoid triggering on very long accidental text
    if (afterStart.length > 80) return null
    return afterStart
}

private fun TextFieldValue.insertWikiSuggestion(title: String): TextFieldValue {
    val cursor = selection.min.coerceIn(0, text.length)
    val before = text.substring(0, cursor)
    val start = before.lastIndexOf("[[")
    if (start == -1) return this
    val replacement = "[[$title]]"
    val newText = text.substring(0, start) + replacement + text.substring(cursor)
    val newCursor = start + replacement.length
    return copy(text = newText, selection = TextRange(newCursor))
}

private fun counts(content: String): Pair<Int, Int> {
    val words = content.trim().split(Regex("\\s+")).filter { it.isNotBlank() }.size
    return words to content.length
}
