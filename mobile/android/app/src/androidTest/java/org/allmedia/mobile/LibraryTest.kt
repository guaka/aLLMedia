package org.allmedia.mobile

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import org.junit.*
import java.io.File
import java.util.UUID
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONArray
import androidx.core.content.FileProvider
import androidx.media3.ui.PlayerView
import android.view.View
import android.view.ViewGroup
import java.nio.ByteBuffer
import java.nio.ByteOrder

class LibraryTest {
    @get:Rule val ui = createAndroidComposeRule<MainActivity>()
    private val title = "Fixture-${UUID.randomUUID()}"

    @Test fun categoriesSearchAndRemoval() {
        val episode = File(ui.activity.filesDir, "Library/$title.S01E02.mp4")
        episode.parentFile!!.mkdirs()
        check(episode.createNewFile())
        try {
            ui.activityRule.scenario.recreate()
            val row = ui.onNodeWithText(episode.nameWithoutExtension)
            ui.onNodeWithText("TV").performClick()
            row.assertIsDisplayed()
            ui.onNodeWithText("Films").performClick()
            row.assertDoesNotExist()
            ui.onNodeWithText("All").performClick()
            val search = ui.onNode(hasSetTextAction())
            search.performTextInput("unrelated")
            row.assertDoesNotExist()
            search.performTextReplacement(title.lowercase())
            row.assertIsDisplayed()
            ui.onNodeWithText("Remove").performClick()
            row.assertDoesNotExist()
            Assert.assertFalse(episode.exists())
        } finally { episode.delete() }
    }

    private fun readBook(name: String) {
        val book = File(ui.activity.filesDir, "Library/$title.epub")
        book.parentFile!!.mkdirs()
        check(book.createNewFile())
        try {
            val assets = InstrumentationRegistry.getInstrumentation().context.assets
            assets.open("$name.epub").use { input -> book.outputStream().use { input.copyTo(it) } }
            ui.activityRule.scenario.recreate()
            ui.onNodeWithText("Books").performClick()
            ui.onNodeWithText(title).performClick()
            if (name == "text") {
                val json = assets.open("expected.json").bufferedReader().use { it.readText() }
                val expected = JSONArray(json)
                ui.waitUntil(5000) { ui.onAllNodesWithText("Introduction").fetchSemanticsNodes().isNotEmpty() }
                for (i in 0 until expected.length()) {
                    ui.onNodeWithText(expected.getString(i)).assertExists()
                }
                ui.onNodeWithText("secret", substring = true).assertDoesNotExist()
                Assert.assertEquals(expected.toString(), Core.request("epub", book.path))
            } else {
                ui.waitUntil(5000) {
                    ui.onAllNodesWithText("Cannot read", substring = true).fetchSemanticsNodes().isNotEmpty()
                }
            }
            ui.onNodeWithText("‹ Library").performClick()
            ui.onNodeWithText(title).assertIsDisplayed()
        } finally { book.delete() }
    }

    @Test fun openBookAndReturn() = readBook("text")
    @Test fun rejectEntities() = readBook("entity")
    @Test fun rejectOversizedChapter() = readBook("large")

    @Test fun importAndPlayLocalAudio() {
        val context = ui.activity
        val storage = Storage(context)
        val source = File(storage.library, "source-$title/$title.wav")
        val copy = File(storage.library, source.name)
        check(source.parentFile!!.mkdirs())
        try {
            // Ten seconds of mono silence at 8 kHz.
            val wav = ByteBuffer.allocate(160044).order(ByteOrder.LITTLE_ENDIAN)
            wav.put("RIFF".toByteArray()).putInt(160036).put("WAVEfmt ".toByteArray())
                .putInt(16).putShort(1).putShort(1).putInt(8000).putInt(16000)
                .putShort(2).putShort(16).put("data".toByteArray()).putInt(160000)
            source.writeBytes(wav.array())
            val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", source)
            storage.copyDocument(uri)
            Assert.assertTrue(runCatching { storage.copyDocument(uri) }.isFailure)
            Assert.assertArrayEquals(source.readBytes(), copy.readBytes())
            ui.activityRule.scenario.recreate()
            ui.onNodeWithText("Music").performClick()
            ui.onNodeWithText(title).performClick()
            fun playing(view: View): Boolean = when (view) {
                is PlayerView -> view.player?.isPlaying == true && view.player!!.currentPosition > 0
                is ViewGroup -> (0 until view.childCount).any { playing(view.getChildAt(it)) }
                else -> false
            }
            val window = ui.activity.window
            ui.waitUntil(10000) { ui.runOnUiThread { playing(window.decorView) } }
            ui.onNodeWithText("‹ Library").performClick()
            ui.onNodeWithText(title).assertIsDisplayed()
        } finally {
            source.delete()
            source.parentFile!!.delete()
            copy.delete()
        }
    }
}
