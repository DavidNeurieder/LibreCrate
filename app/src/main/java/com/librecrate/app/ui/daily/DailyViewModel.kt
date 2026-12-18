package com.librecrate.app.ui.daily

import android.app.Application
import android.content.Context
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.librecrate.app.LibreCrateApplication
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import java.time.LocalDate

class DailyViewModel(application: Application) : AndroidViewModel(application) {
    private val vault = (application as LibreCrateApplication).vaultRepository
    private val prefs = application.getSharedPreferences("librecrate_notes", Context.MODE_PRIVATE)
    private val _currentDate = MutableStateFlow<LocalDate>(LocalDate.now())
    val currentDate: StateFlow<LocalDate> = _currentDate.asStateFlow()
    private val _noteId = MutableStateFlow<String?>(null)
    val noteId: StateFlow<String?> = _noteId.asStateFlow()

    private val _tasks = MutableStateFlow<List<uniffi.vault_native.NoteTaskRow>>(emptyList())
    val tasks: StateFlow<List<uniffi.vault_native.NoteTaskRow>> = _tasks.asStateFlow()

    fun getDailyTemplate(): String = prefs.getString(KEY_DAILY_TEMPLATE, DEFAULT_DAILY_TEMPLATE) ?: DEFAULT_DAILY_TEMPLATE

    fun setDailyTemplate(template: String) {
        prefs.edit().putString(KEY_DAILY_TEMPLATE, template).apply()
    }

    init {
        refresh()
    }

    fun refresh() {
        viewModelScope.launch {
            val date = _currentDate.value
            _noteId.value = ensureNote(date)
            _tasks.value = if (_noteId.value != null) {
                vault.listNoteTasks(_noteId.value!!).filter { !it.isCompleted }
            } else {
                emptyList()
            }
        }
    }

    fun prevDay() {
        goTo(_currentDate.value.minusDays(1))
    }

    fun nextDay() {
        goTo(_currentDate.value.plusDays(1))
    }

    fun goTo(date: LocalDate) {
        if (date != _currentDate.value) {
            _currentDate.value = date
            refresh()
        }
    }

    suspend fun ensureNote(date: LocalDate): String {
        val title = date.toString()
        val existing = vault.listDocuments().firstOrNull {
            it.title == title && it.mimeType == "text/markdown" && !it.isArchived
        }
        if (existing != null) return existing.id
        val id = java.util.UUID.randomUUID().toString()
        val content = getDailyTemplate().replace("{{date}}", title)
        val created = vault.importDocument(
            id = id,
            title = title,
            fileData = content.toByteArray(),
            mimeType = "text/markdown",
            author = "",
            description = title,
            textContent = content,
        )
        return created ?: id
    }

    companion object {
        private const val KEY_DAILY_TEMPLATE = "daily_template"
        const val DEFAULT_DAILY_TEMPLATE = "# {{date}}\n\n## Priorities\n- [ ] \n\n## Notes\n\n## Done\n- [ ] \n"
    }
}
