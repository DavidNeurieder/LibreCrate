package com.librecrate.app.ui.tasks

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.librecrate.app.LibreCrateApplication
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import uniffi.vault_native.NoteTaskRow

class TasksViewModel(application: Application) : AndroidViewModel(application) {
    private val vault = (application as LibreCrateApplication).vaultRepository
    private val _tasks = MutableStateFlow<List<NoteTaskRow>>(emptyList())
    val tasks = _tasks.asStateFlow()

    fun load() {
        viewModelScope.launch {
            _tasks.value = vault.listOpenTasks()
        }
    }
}
