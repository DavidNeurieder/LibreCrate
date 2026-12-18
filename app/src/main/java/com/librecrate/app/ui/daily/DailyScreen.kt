package com.librecrate.app.ui.daily

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import java.time.LocalDate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DailyScreen(
    onBack: () -> Unit,
    onOpenNote: (String) -> Unit,
    viewModel: DailyViewModel = viewModel(),
) {
    val date by viewModel.currentDate.collectAsState()
    val noteId by viewModel.noteId.collectAsState()
    val tasks by viewModel.tasks.collectAsState()
    var jumpText by remember { mutableStateOf(date.toString()) }
    var showTemplate by remember { mutableStateOf(false) }
    var templateText by remember { mutableStateOf("") }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Daily") },
                navigationIcon = {
                    IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back") }
                },
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(onClick = viewModel::prevDay) { Text("<") }
                Button(onClick = {
                    val today = LocalDate.now()
                    jumpText = today.toString()
                    viewModel.goTo(today)
                }) { Text("Today") }
                Button(onClick = viewModel::nextDay) { Text(">") }
                TextButton(onClick = {
                    templateText = viewModel.getDailyTemplate()
                    showTemplate = true
                }) { Text("Template") }
            }
            Text(
                text = "Current date: ${date}",
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
            )
            OutlinedTextField(
                value = jumpText,
                onValueChange = {
                    jumpText = it
                    val trimmed = it.trim()
                    if (Regex("\\d{4}-\\d{2}-\\d{2}").matches(trimmed)) {
                        try {
                            viewModel.goTo(LocalDate.parse(trimmed))
                        } catch (_: Exception) {
                        }
                    }
                },
                label = { Text("Jump to date (yyyy-MM-dd)") },
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
            )
            noteId?.let { id ->
                Text(
                    text = "Daily note: $id",
                    style = MaterialTheme.typography.labelMedium,
                    modifier = Modifier
                        .clickable { onOpenNote(id) }
                        .padding(start = 16.dp, top = 8.dp),
                    color = MaterialTheme.colorScheme.primary,
                )
            }
            if (tasks.isNotEmpty()) {
                Text(
                    text = "Open tasks for this day",
                    style = MaterialTheme.typography.labelMedium,
                    modifier = Modifier.padding(start = 16.dp, top = 8.dp),
                )
                tasks.forEach { task ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onOpenNote(task.noteId) }
                            .padding(horizontal = 16.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(task.text)
                    }
                }
            }
        }
    }

    if (showTemplate) {
        AlertDialog(
            onDismissRequest = { showTemplate = false },
            title = { Text("Daily note template") },
            text = {
                Column {
                    Text("Use {{date}} for the note date.", style = MaterialTheme.typography.bodySmall)
                    OutlinedTextField(
                        value = templateText,
                        onValueChange = { templateText = it },
                        modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                        minLines = 6,
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    viewModel.setDailyTemplate(templateText)
                    showTemplate = false
                }) { Text("Save") }
            },
            dismissButton = {
                TextButton(onClick = { showTemplate = false }) { Text("Cancel") }
            },
        )
    }
}
