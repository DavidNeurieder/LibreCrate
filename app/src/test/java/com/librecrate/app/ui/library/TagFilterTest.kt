package com.librecrate.app.ui.library

import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.model.Document
import com.librecrate.app.data.model.Tag
import com.librecrate.app.data.vault.VaultRepository
import io.mockk.coEvery
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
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

@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class TagFilterTest {

    private val testDispatcher = UnconfinedTestDispatcher()
    private val tagsFlow = MutableStateFlow<List<Tag>>(emptyList())
    private val mockVault = mockk<VaultRepository>(relaxed = true)
    private val mockApp = mockk<LibreCrateApplication>(relaxed = true)
    private lateinit var viewModel: LibraryViewModel

    @Before
    fun setUp() {
        Dispatchers.setMain(testDispatcher)
        tagsFlow.value = emptyList()
        every { mockApp.vaultRepository } returns mockVault
        every { mockVault.tags } returns tagsFlow
        viewModel = LibraryViewModel(mockApp)
    }

    @After
    fun tearDown() {
        Dispatchers.resetMain()
    }

    @Test
    fun `tag filter loads documents for the selected tag`() = runTest(testDispatcher) {
        val tag = Tag(id = "tag1", name = "Work", color = 0)
        tagsFlow.value = listOf(tag)
        val doc = Document(id = "1", title = "Report", fileName = "r.md", mimeType = "text/markdown")
        coEvery { mockVault.getDocumentsForTag("tag1") } returns listOf(doc)

        viewModel.setTagFilter("tag1")
        advanceUntilIdle()

        assertEquals(listOf(doc), viewModel.tagFiltered.value)
    }

    @Test
    fun `tag filter cleared when cleared`() = runTest(testDispatcher) {
        val tag = Tag(id = "tag1", name = "Work", color = 0)
        tagsFlow.value = listOf(tag)
        val doc = Document(id = "1", title = "Report", fileName = "r.md", mimeType = "text/markdown")
        coEvery { mockVault.getDocumentsForTag("tag1") } returns listOf(doc)

        viewModel.setTagFilter("tag1")
        advanceUntilIdle()
        assertEquals(listOf(doc), viewModel.tagFiltered.value)

        viewModel.setTagFilter(null)
        advanceUntilIdle()
        assertEquals(emptyList<Document>(), viewModel.tagFiltered.value)
    }
}
