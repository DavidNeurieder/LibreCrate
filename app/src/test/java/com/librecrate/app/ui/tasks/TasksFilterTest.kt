package com.librecrate.app.ui.tasks

import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.vault.VaultRepository
import io.mockk.coEvery
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import uniffi.vault_native.NoteTaskRow

@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class TasksFilterTest {

    private val testDispatcher = UnconfinedTestDispatcher()
    private val mockVault = mockk<VaultRepository>(relaxed = true)
    private val mockApp = mockk<LibreCrateApplication>(relaxed = true)
    private lateinit var viewModel: TasksViewModel

    @Before
    fun setUp() {
        Dispatchers.setMain(testDispatcher)
        every { mockApp.vaultRepository } returns mockVault
        viewModel = TasksViewModel(mockApp)
    }

    @After
    fun tearDown() {
        Dispatchers.resetMain()
    }

    @Test
    fun `done filter shows only completed tasks`() = runTest(testDispatcher) {
        val open = NoteTaskRow(noteId = "1", lineNo = 0, text = "open task", isCompleted = false)
        val done = NoteTaskRow(noteId = "1", lineNo = 1, text = "done task", isCompleted = true)
        coEvery { mockVault.listAllTasks() } returns listOf(open, done)

        viewModel.setFilter(TaskFilter.DONE)
        advanceUntilIdle()

        assertEquals(listOf(done), viewModel.tasks.value)
    }

    @Test
    fun `open filter shows only open tasks`() = runTest(testDispatcher) {
        val open = NoteTaskRow(noteId = "1", lineNo = 0, text = "open task", isCompleted = false)
        val done = NoteTaskRow(noteId = "1", lineNo = 1, text = "done task", isCompleted = true)
        coEvery { mockVault.listAllTasks() } returns listOf(open, done)

        viewModel.setFilter(TaskFilter.OPEN)
        advanceUntilIdle()

        assertEquals(listOf(open), viewModel.tasks.value)
    }
}
