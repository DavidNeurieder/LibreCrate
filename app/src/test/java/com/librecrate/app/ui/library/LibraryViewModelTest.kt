package com.librecrate.app.ui.library

import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.data.model.Document
import com.librecrate.app.data.vault.VaultRepository
import io.mockk.coEvery
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import uniffi.vault_native.DocumentSearchHit

@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class LibraryViewModelTest {

    private val testDispatcher = UnconfinedTestDispatcher()
    private val documentsFlow = MutableStateFlow<List<Document>>(emptyList())
    private val mockVault = mockk<VaultRepository>(relaxed = true)
    private val mockApp = mockk<LibreCrateApplication>(relaxed = true)
    private lateinit var viewModel: LibraryViewModel

    @Before
    fun setUp() {
        Dispatchers.setMain(testDispatcher)
        documentsFlow.value = emptyList()
        every { mockApp.vaultRepository } returns mockVault
        every { mockVault.documents } returns documentsFlow
        viewModel = LibraryViewModel(mockApp)
    }

    @After
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun TestScope.keepSearchActive() {
        backgroundScope.launch { viewModel.searchResults.collect { } }
    }

    @Test
    fun `search results empty when query is blank`() = runTest(testDispatcher) {
        keepSearchActive()
        viewModel.search("")
        advanceUntilIdle()
        assertTrue(viewModel.searchResults.value.isEmpty())
    }

    @Test
    fun `search results returns documents from vault`() = runTest(testDispatcher) {
        keepSearchActive()
        documentsFlow.value = listOf(
            Document(
                id = "1", title = "Doc One", fileName = "doc.pdf",
                mimeType = "application/pdf", pageCount = 10, author = "Author",
                description = "The quick fox jumps",
            )
        )
        coEvery { mockVault.searchLibraryHits("fox") } returns listOf(
            DocumentSearchHit(documentId = "1", title = "Doc One", format = "pdf", rank = 1.0, snippet = "The quick <b>fox</b> jumps", locationKind = "page", locationKey = "1", locationLabel = "Page 1", pageNumber = 1, matchCount = 1u),
        )

        viewModel.search("fox")
        advanceUntilIdle()

        assertEquals(1, viewModel.searchResults.value.size)
        assertTrue(viewModel.searchResults.value[0].matches[0].snippet.contains("fox"))
    }

    @Test
    fun `search results are empty after clearing query`() = runTest(testDispatcher) {
        keepSearchActive()
        documentsFlow.value = listOf(
            Document(
                id = "1", title = "Doc", fileName = "doc.txt",
                mimeType = "text/plain",
                description = "some text",
            )
        )
        coEvery { mockVault.searchLibraryHits("text") } returns listOf(
            DocumentSearchHit(documentId = "1", title = "Doc", format = "txt", rank = 1.0, snippet = "some <b>text</b>", locationKind = "page", locationKey = "1", locationLabel = "Page 1", pageNumber = 1, matchCount = 1u),
        )

        viewModel.search("text")
        advanceUntilIdle()
        assertEquals(1, viewModel.searchResults.value.size)

        viewModel.search("")
        advanceUntilIdle()
        assertTrue(viewModel.searchResults.value.isEmpty())
    }

    @Test
    fun `search results are updated on new query`() = runTest(testDispatcher) {
        keepSearchActive()

        viewModel.search("fox")
        advanceUntilIdle()
        assertTrue(viewModel.searchResults.value.isEmpty())

        documentsFlow.value = listOf(
            Document(
                id = "2", title = "Rabbit Facts", fileName = "rabbit.pdf",
                mimeType = "application/pdf", author = "Nature",
                description = "the quick rabbit",
            )
        )
        coEvery { mockVault.searchLibraryHits("rabbit") } returns listOf(
            DocumentSearchHit(documentId = "2", title = "Rabbit Facts", format = "pdf", rank = 1.0, snippet = "the quick <b>rabbit</b>", locationKind = "page", locationKey = "1", locationLabel = "Page 1", pageNumber = 1, matchCount = 1u),
        )

        viewModel.search("rabbit")
        advanceUntilIdle()
        assertEquals(1, viewModel.searchResults.value.size)
        assertEquals("2", viewModel.searchResults.value[0].id)
    }

    @Test
    fun `search results include additional page matches`() = runTest(testDispatcher) {
        keepSearchActive()
        documentsFlow.value = listOf(
            Document(
                id = "1", title = "Multi Match Doc", fileName = "doc.pdf",
                mimeType = "application/pdf", pageCount = 3, author = "Author",
                description = "a document",
            )
        )
        coEvery { mockVault.searchLibraryHits("fox") } returns listOf(
            DocumentSearchHit(documentId = "1", title = "Multi Match Doc", format = "pdf", rank = 1.0, snippet = "The quick <b>fox</b> jumps", locationKind = "page", locationKey = "1", locationLabel = "Page 1", pageNumber = 1, matchCount = 3u),
            DocumentSearchHit(documentId = "1", title = "Multi Match Doc", format = "pdf", rank = 0.9, snippet = "Another <b>fox</b> sighting on page 2", locationKind = "page", locationKey = "2", locationLabel = "Page 2", pageNumber = 2, matchCount = 3u),
            DocumentSearchHit(documentId = "1", title = "Multi Match Doc", format = "pdf", rank = 0.8, snippet = "Third <b>fox</b> reference on page 3", locationKind = "page", locationKey = "3", locationLabel = "Page 3", pageNumber = 3, matchCount = 3u),
        )

        viewModel.search("fox")
        advanceUntilIdle()

        assertEquals(1, viewModel.searchResults.value.size)
        assertEquals(3, viewModel.searchResults.value[0].matches.size)
        assertTrue(viewModel.searchResults.value[0].matches[0].snippet.contains("fox"))
        assertEquals(2, viewModel.searchResults.value[0].matches[1].pageNumber)
        assertEquals(3, viewModel.searchResults.value[0].matches[2].pageNumber)
    }

    @Test
    fun `search does not trigger when query is blank`() = runTest(testDispatcher) {
        keepSearchActive()
        viewModel.search("")
        advanceUntilIdle()
        assertTrue(viewModel.searchResults.value.isEmpty())
    }
}
