package com.librecrate.app.ui.graph

import android.app.Application
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.model.Document
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import uniffi.vault_native.NoteLinkRow

data class GraphEntry(
    val note: Document,
    val outgoing: List<NoteLinkRow>,
    val backlinkCount: Int,
)

class GraphViewModel(application: Application) : AndroidViewModel(application) {
    private val vault = (application as LibreCrateApplication).vaultRepository
    private val _entries = MutableStateFlow<List<GraphEntry>>(emptyList())
    val entries = _entries.asStateFlow()

    fun load() {
        viewModelScope.launch {
            val docs = vault.listDocuments().filter { it.mimeType == "text/markdown" && !it.isArchived }
            _entries.value = docs.map { doc ->
                val outgoing = vault.listNoteOutgoingLinks(doc.id)
                val backlinks = vault.listNoteBacklinks(doc.id)
                GraphEntry(doc, outgoing, backlinks.size)
            }.filter { it.outgoing.isNotEmpty() || it.backlinkCount > 0 }
                .sortedByDescending { it.outgoing.size + it.backlinkCount }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun GraphScreen(
    onBack: () -> Unit,
    onOpenNote: (String) -> Unit,
    viewModel: GraphViewModel = viewModel(),
) {
    val entries by viewModel.entries.collectAsState()
    LaunchedEffect(Unit) { viewModel.load() }
    Scaffold(topBar = {
        TopAppBar(
            title = { Text("Note graph") },
            navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back") } }
        )
    }) { padding ->
        if (entries.isEmpty()) {
            Box(Modifier.fillMaxSize().padding(padding), contentAlignment = androidx.compose.ui.Alignment.Center) {
                Text("No linked notes yet")
            }
        } else {
            LazyColumn(
                modifier = Modifier.fillMaxSize().padding(padding),
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                items(entries, key = { it.note.id }) { entry ->
                    Card(modifier = Modifier.fillMaxWidth().clickable { onOpenNote(entry.note.id) }) {
                        Column(Modifier.padding(12.dp)) {
                            Text(entry.note.title.ifBlank { "(untitled)" }, style = MaterialTheme.typography.titleSmall)
                            Text(
                                "${entry.outgoing.size} outgoing · ${entry.backlinkCount} backlinks",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            entry.outgoing.forEach { link ->
                                val target = link.targetTitle.ifBlank { link.linkText }
                                val resolved = if (link.targetNoteId != null) "→ $target" else "→ $target (unresolved)"
                                Text(
                                    text = resolved,
                                    style = MaterialTheme.typography.bodySmall,
                                    modifier = Modifier.padding(top = 2.dp).clickable(enabled = link.targetNoteId != null) {
                                        link.targetNoteId?.let(onOpenNote)
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
