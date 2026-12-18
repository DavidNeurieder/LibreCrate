package com.librecrate.app.ui.tasks

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.librecrate.app.LibreCrateApplication
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import uniffi.vault_native.NoteTaskRow

enum class TaskFilter { OPEN, DONE, ALL }

class TasksViewModel(application: Application) : AndroidViewModel(application) {
    private val vault = (application as LibreCrateApplication).vaultRepository
    private val _filter = MutableStateFlow(TaskFilter.OPEN)
    val filter: StateFlow<TaskFilter> = _filter.asStateFlow()
    private val _tasks = MutableStateFlow<List<NoteTaskRow>>(emptyList())
    val tasks = _tasks.asStateFlow()

    init {
        viewModelScope.launch { refresh() }
    }

    fun setFilter(filter: TaskFilter) {
        _filter.value = filter
        refresh()
    }

    fun load() {
        refresh()
    }

    fun toggleTask(task: NoteTaskRow) {
        viewModelScope.launch {
            val ok = vault.toggleNoteTask(task.noteId, task.lineNo)
            if (ok) refresh()
        }
    }

    private fun refresh() {
        viewModelScope.launch {
            val all = vault.listAllTasks()
            val filtered = when (_filter.value) {
                TaskFilter.OPEN -> all.filter { !it.isCompleted }
                TaskFilter.DONE -> all.filter { it.isCompleted }
                TaskFilter.ALL -> all
            }
            _tasks.value = filtered
        }
    }
}
