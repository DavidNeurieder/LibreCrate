package com.librecrate.app.ui.viewer

import android.content.Intent
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.readium.r2.navigator.epub.EpubNavigatorFragment
import org.readium.r2.shared.publication.Locator
import java.io.File

@RunWith(AndroidJUnit4::class)
class EpubReaderRotationInstrumentedTest {

    /** Rotation recreates the activity (no configChanges), saving and restoring the locator. */
    @Test
    fun recreationPreservesCurrentEpubLocator() {
        val context = ApplicationProvider.getApplicationContext<android.content.Context>()
        val file = copyResourceToCache(context, "test_3chapter.epub")
        val intent = Intent(context, EpubReaderActivity::class.java).apply {
            putExtra("file_path", file.absolutePath)
            putExtra("document_id", "rotation-test-doc")
        }

        val scenario = ActivityScenario.launch<EpubReaderActivity>(intent)
        try {
            waitForFragment(scenario)
            scenario.onActivity { activity ->
                val frag = fragment(activity)
                assertEquals("OEBPS/chapter1.xhtml", frag.currentLocator.value.href.toString())
                val target = Locator.fromJSON(
                    JSONObject("""{"href":"/OEBPS/chapter3.xhtml","type":"application/xhtml+xml","locations":{"progression":0.5}}"""),
                ) ?: error("Failed to build locator")
                check(frag.go(target, false)) { "go(chapter3) failed" }
            }
            waitForCondition {
                var href = ""
                scenario.onActivity { activity -> href = fragment(activity).currentLocator.value.href.toString() }
                href.contains("OEBPS/chapter3.xhtml")
            }
            var before: Locator? = null
            scenario.onActivity { activity ->
                before = Locator.fromJSON(JSONObject(fragment(activity).currentLocator.value.toJSON().toString()))
            }
            val expected = before ?: error("No locator before recreation")

            scenario.recreate()

            waitForFragment(scenario)
            waitForCondition {
                var href = ""
                scenario.onActivity { activity -> href = fragment(activity).currentLocator.value.href.toString() }
                href.contains("OEBPS/chapter3.xhtml")
            }
            scenario.onActivity { activity ->
                val restored = fragment(activity).currentLocator.value
                assertEquals("Chapter should survive recreation: ${restored.toJSON()}",
                    expected.href.toString(), restored.href.toString())
                val expectedProgression = expected.locations.progression
                val actualProgression = restored.locations.progression
                if (expectedProgression != null && actualProgression != null) {
                    assertEquals("Progression should survive recreation", expectedProgression, actualProgression, 0.15)
                }
            }
        } finally {
            scenario.close()
        }
    }

    private fun copyResourceToCache(context: android.content.Context, name: String): File {
        val target = File(context.cacheDir, "rotation_${System.nanoTime()}_$name")
        javaClass.classLoader.getResourceAsStream(name).use { input ->
            target.outputStream().use { output -> input!!.copyTo(output) }
        }
        return target
    }

    private fun fragment(activity: EpubReaderActivity): EpubNavigatorFragment =
        activity.supportFragmentManager.findFragmentById(activity.containerId) as? EpubNavigatorFragment
            ?: error("EpubNavigatorFragment not attached")

    private fun waitForFragment(scenario: ActivityScenario<EpubReaderActivity>) {
        waitForCondition {
            var attached = false
            scenario.onActivity { activity -> attached = fragmentOrNull(activity) != null }
            attached
        }
    }

    private fun fragmentOrNull(activity: EpubReaderActivity): EpubNavigatorFragment? =
        activity.supportFragmentManager.findFragmentById(activity.containerId) as? EpubNavigatorFragment

    private fun waitForCondition(timeoutMs: Long = 15_000, condition: () -> Boolean) {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (System.currentTimeMillis() < deadline) {
            try {
                if (condition()) return
            } catch (_: IllegalStateException) {
                // Activity may be transiently destroyed during recreation.
            }
            Thread.sleep(100)
        }
        error("Condition not met within ${timeoutMs}ms")
    }
}
