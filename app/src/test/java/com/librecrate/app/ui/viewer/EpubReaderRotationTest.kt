package com.librecrate.app.ui.viewer

import android.os.Bundle
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.readium.r2.shared.publication.Locator

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class EpubReaderRotationTest {

    @Test
    fun `saved locator round trips through instance state`() {
        val locator = Locator.fromJSON(
            JSONObject(
                """{"href":"/OEBPS/chap2.xhtml","type":"application/xhtml+xml",
                   "locations":{"progression":0.42,"position":17}}""",
            ),
        ) ?: error("Failed to construct test locator")

        val bundle = Bundle()
        saveEpubLocator(bundle, locator)

        val restored = restoreEpubLocator(bundle)
        assertEquals("/OEBPS/chap2.xhtml", restored?.href.toString())
        assertEquals(0.42, restored?.locations?.progression ?: -1.0, 0.0001)
        assertEquals(17, restored?.locations?.position)
    }

    @Test
    fun `missing or malformed saved locator returns null`() {
        assertNull(restoreEpubLocator(null))
        assertNull(restoreEpubLocator(Bundle()))

        val malformed = Bundle().apply { putString("locator_json", "not-json") }
        assertNull(restoreEpubLocator(malformed))
    }
}
