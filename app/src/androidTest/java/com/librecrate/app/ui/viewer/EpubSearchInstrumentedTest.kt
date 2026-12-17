package com.librecrate.app.ui.viewer

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.librecrate.app.LibreCrateApplication
import com.librecrate.app.reader.epub.EpubDocumentProcessor
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.UUID
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

@RunWith(AndroidJUnit4::class)
class EpubSearchInstrumentedTest {

    private lateinit var app: LibreCrateApplication
    private val importedIds = mutableListOf<String>()
    private val tempFiles = mutableListOf<File>()

    @Before
    fun setUp() {
        app = ApplicationProvider.getApplicationContext() as LibreCrateApplication
        wipeDatabase(app)
        app.encryptionManager.initializeWithPassword("epub-search-test")
        val masterKey = checkNotNull(app.encryptionManager.getMasterKeyForSession())
        runBlocking { check(app.vaultRepository.open(masterKey)) { "vault.open() failed" } }
    }

    @After
    fun tearDown() {
        runBlocking {
            importedIds.forEach { app.vaultRepository.deleteDocumentFull(it) }
            app.vaultRepository.close()
        }
        app.encryptionManager.lock()
        tempFiles.forEach { if (it.exists()) it.delete() }
    }

    @Test
    fun searchInsideEpubFindsTextFromSpine() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val docId = importSearchableEpub(context)
        val hits = runBlocking { app.vaultRepository.searchDocumentHits(docId, "instrumented") }
        assertEquals("search inside the ebook should find the spine word", 1, hits.size)
        assertEquals("section", hits[0].locationKind)
        assertEquals(1, hits[0].pageNumber)
        assertTrue(hits[0].snippet.contains("instrumented"))
    }

    private fun importSearchableEpub(context: Context): String {
        val docId = UUID.randomUUID().toString()
        val epub = createSearchTestEpub(context)
        tempFiles.add(epub)
        val extracted = runBlocking { EpubDocumentProcessor().process(epub, "application/epub+zip") }
        assertTrue("spine text must be extracted", extracted.textContent?.contains("instrumented") == true)
        runBlocking {
            assertEquals(
                docId,
                app.vaultRepository.importDocument(
                    id = docId, title = "Search EPUB", fileData = epub.readBytes(),
                    mimeType = "application/epub+zip", author = "", description = "",
                    textContent = extracted.textContent,
                ),
            )
        }
        importedIds.add(docId)
        return docId
    }

    @Test
    fun reindexMakesLegacyEpubSearchable() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val docId = UUID.randomUUID().toString()
        val epub = createSearchTestEpub(context)
        tempFiles.add(epub)
        // Simulate a legacy import that stored no extracted text.
        runBlocking {
            app.vaultRepository.importDocument(
                id = docId, title = "Legacy EPUB", fileData = epub.readBytes(),
                mimeType = "application/epub+zip", author = "", description = "",
                textContent = null,
            )
        }
        importedIds.add(docId)
        assertEquals(0, runBlocking { app.vaultRepository.searchDocumentHits(docId, "instrumented") }.size)

        val reindexed = runBlocking { app.vaultRepository.reindexEpubTextContent() }
        assertTrue("legacy EPUB should be re-extracted", reindexed >= 1)
        val hits = runBlocking { app.vaultRepository.searchDocumentHits(docId, "instrumented") }
        assertEquals(1, hits.size)
        assertEquals(1, hits[0].pageNumber)
    }

    @Test
    fun searchInsideEpubWithEncodedSpineHref() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val docId = UUID.randomUUID().toString()
        val epub = createEncodedHrefEpub(context)
        tempFiles.add(epub)
        val extracted = runBlocking { EpubDocumentProcessor().process(epub, "application/epub+zip") }
        assertTrue(
            "percent-encoded spine hrefs must still be extracted",
            extracted.textContent?.contains("encoded") == true,
        )
        runBlocking {
            app.vaultRepository.importDocument(
                id = docId, title = "Encoded EPUB", fileData = epub.readBytes(),
                mimeType = "application/epub+zip", author = "", description = "",
                textContent = extracted.textContent,
            )
        }
        importedIds.add(docId)
        val hits = runBlocking { app.vaultRepository.searchDocumentHits(docId, "encoded") }
        assertEquals(1, hits.size)
        assertEquals(1, hits[0].pageNumber)
    }

    private fun createEncodedHrefEpub(context: Context): File {
        val file = File(context.cacheDir, "epub_encoded_${System.nanoTime()}.epub")
        val opf = """
            <?xml version="1.0"?>
            <package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="bookid">
                <metadata>
                    <dc:title xmlns:dc="http://purl.org/dc/elements/1.1/">Encoded</dc:title>
                </metadata>
                <manifest>
                    <item id="c1" href="Chapter%201.xhtml#start" media-type="application/xhtml+xml"/>
                </manifest>
                <spine><itemref idref="c1"/></spine>
            </package>
        """.trimIndent()
        val xhtml = """<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><body><p>An encoded chapter with searchable words.</p></body></html>"""
        val container = """<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"""
        ZipOutputStream(file.outputStream()).use { zos ->
            zos.putNextEntry(ZipEntry("mimetype")); zos.write("application/epub+zip".toByteArray()); zos.closeEntry()
            zos.putNextEntry(ZipEntry("META-INF/container.xml")); zos.write(container.toByteArray()); zos.closeEntry()
            zos.putNextEntry(ZipEntry("OEBPS/content.opf")); zos.write(opf.toByteArray()); zos.closeEntry()
            zos.putNextEntry(ZipEntry("OEBPS/Chapter 1.xhtml")); zos.write(xhtml.toByteArray()); zos.closeEntry()
        }
        return file
    }

    private fun wipeDatabase(context: Context) {
        context.getDatabasePath("librecrate.db").let { dbFile ->
            dbFile.delete()
            File(dbFile.parentFile, "librecrate.db-wal").delete()
            File(dbFile.parentFile, "librecrate.db-shm").delete()
        }
        File(context.filesDir, "encryption").deleteRecursively()
    }

    private fun createSearchTestEpub(context: Context): File {
        val file = File(context.cacheDir, "epub_search_${System.nanoTime()}.epub")
        val opfContent = """
            <?xml version="1.0"?>
            <package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="bookid">
                <metadata>
                    <dc:title xmlns:dc="http://purl.org/dc/elements/1.1/">Test Book</dc:title>
                    <dc:creator xmlns:dc="http://purl.org/dc/elements/1.1/">Author</dc:creator>
                </metadata>
                <manifest>
                    <item id="chapter1" href="chapter1.xhtml" media-type="application/xhtml+xml"/>
                </manifest>
                <spine>
                    <itemref idref="chapter1"/>
                </spine>
            </package>
        """.trimIndent()
        val xhtmlContent = """
            <?xml version="1.0" encoding="utf-8"?>
            <html xmlns="http://www.w3.org/1999/xhtml">
            <head><title>Test Book</title></head>
            <body><p>Hello from instrumented search test!</p></body>
            </html>
        """.trimIndent()
        val containerXml = """
            <?xml version="1.0"?>
            <container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
                <rootfiles>
                    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
                </rootfiles>
            </container>
        """.trimIndent()
        ZipOutputStream(file.outputStream()).use { zos ->
            zos.putNextEntry(ZipEntry("mimetype")); zos.write("application/epub+zip".toByteArray()); zos.closeEntry()
            zos.putNextEntry(ZipEntry("META-INF/container.xml")); zos.write(containerXml.toByteArray()); zos.closeEntry()
            zos.putNextEntry(ZipEntry("OEBPS/content.opf")); zos.write(opfContent.toByteArray()); zos.closeEntry()
            zos.putNextEntry(ZipEntry("OEBPS/chapter1.xhtml")); zos.write(xhtmlContent.toByteArray()); zos.closeEntry()
        }
        return file
    }
}
