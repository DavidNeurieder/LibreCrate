package com.librecrate.app.ui.tasks

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Circle
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TasksScreen(
    onBack: () -> Unit,
    onOpenNote: (String) -> Unit,
    onGraphClick: () -> Unit = {},
    viewModel: TasksViewModel = viewModel(),
) {
    val tasks by viewModel.tasks.collectAsState()
    val filter by viewModel.filter.collectAsState()
    LaunchedEffect(Unit) { viewModel.load() }
    Scaffold(topBar = {
        TopAppBar(
            title = { Text("Tasks") },
            navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back") } },
            actions = {
                TextButton(onClick = onGraphClick) { Text("Graph") }
            }
        )
    }) { padding ->
        Column(modifier = Modifier.fillMaxSize().padding(padding)) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                FilterChip(selected = filter == TaskFilter.OPEN, onClick = { viewModel.setFilter(TaskFilter.OPEN) }, label = { Text("Open") })
                FilterChip(selected = filter == TaskFilter.TODAY, onClick = { viewModel.setFilter(TaskFilter.TODAY) }, label = { Text("Today") })
                FilterChip(selected = filter == TaskFilter.UPCOMING, onClick = { viewModel.setFilter(TaskFilter.UPCOMING) }, label = { Text("Upcoming") })
                FilterChip(selected = filter == TaskFilter.DONE, onClick = { viewModel.setFilter(TaskFilter.DONE) }, label = { Text("Done") })
                FilterChip(selected = filter == TaskFilter.ALL, onClick = { viewModel.setFilter(TaskFilter.ALL) }, label = { Text("All") })
            }
            if (tasks.isEmpty()) {
                Box(
                    Modifier.fillMaxSize(),
                    contentAlignment = Alignment.Center,
                ) {
                    Text("No tasks")
                }
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(tasks, key = { it.noteId + ":" + it.lineNo }) { task ->
                        val due = parseTaskDueDate(task.text)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onOpenNote(task.noteId) }
                                .padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(
                                imageVector = if (task.isCompleted) Icons.Filled.Check else Icons.Filled.Circle,
                                contentDescription = if (task.isCompleted) "Completed" else "Open",
                                modifier = Modifier.size(20.dp),
                            )
                            Spacer(Modifier.width(8.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(stripTaskDueDate(task.text).ifBlank { task.text })
                                if (due != null) {
                                    Text(
                                        text = "Due $due",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                            IconButton(onClick = { viewModel.toggleTask(task) }) {
                                Icon(
                                    imageVector = if (task.isCompleted) Icons.Filled.Close else Icons.Filled.Check,
                                    contentDescription = if (task.isCompleted) "Reopen" else "Mark done",
                                )
                            }
                        }
                        HorizontalDivider()
                    }
                }
            }
        }
    }
}
