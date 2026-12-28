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

class LibraryTest {
    @get:Rule val ui = createAndroidComposeRule<MainActivity>()
    private val title = "Fixture-${UUID.randomUUID()}"
    private val assets get() = InstrumentationRegistry.getInstrumentation().context.assets
    private fun fixture(name: String, dest: File) {
        assets.open(name).use { input -> dest.outputStream().use { input.copyTo(it) } }
    }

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
            fixture("$name.epub", book)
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
            } else if (name == "scroll") {
                ui.waitUntil(5000) { ui.onAllNodesWithText("Paragraph 0").fetchSemanticsNodes().isNotEmpty() }
                ui.onNode(hasScrollToIndexAction()).performScrollToIndex(60)
                ui.waitUntil(5000) { book.resumeAt() == 60L }
                ui.onNodeWithText("‹ Library").performClick()
                ui.activityRule.scenario.recreate()
                ui.onNodeWithText(title).performClick()
                ui.waitUntil(5000) { ui.onAllNodesWithText("Paragraph 60").fetchSemanticsNodes().isNotEmpty() }
                ui.onNodeWithText("Paragraph 60").assertIsDisplayed()
                ui.onNodeWithText("Paragraph 0").assertDoesNotExist()
            } else {
                ui.waitUntil(5000) {
                    ui.onAllNodesWithText("Cannot read", substring = true).fetchSemanticsNodes().isNotEmpty()
                }
            }
            ui.onNodeWithText("‹ Library").performClick()
            ui.onNodeWithText(title).assertIsDisplayed()
        } finally { book.delete(); book.checkpoint(0) }
    }

    @Test fun openBookAndReturn() = readBook("text")
    @Test fun rejectEntities() = readBook("entity")
    @Test fun rejectOversizedChapter() = readBook("large")
    @Test fun resumeBook() = readBook("scroll")

    @Test fun importAndPlayLocalAudio() {
        val context = ui.activity
        val storage = Storage(context)
        val source = File(storage.library, "source-$title/$title.wav")
        val copy = File(storage.library, source.name)
        check(source.parentFile!!.mkdirs())
        try {
            fixture("silence.wav", source)
            val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", source)
            storage.copyDocument(uri)
            Assert.assertTrue(runCatching { storage.copyDocument(uri) }.isFailure)
            Assert.assertArrayEquals(source.readBytes(), copy.readBytes())
            check(copy.checkpoint(4000))
            ui.activityRule.scenario.recreate()
            ui.onNodeWithText("Music").performClick()
            ui.onNodeWithText(title).performClick()
            fun player(view: View): androidx.media3.common.Player? = when (view) {
                is PlayerView -> view.player
                is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { player(view.getChildAt(it)) }
                else -> null
            }
            val window = ui.activity.window
            fun position() = ui.runOnUiThread {
                player(window.decorView)?.takeIf { it.isPlaying }?.currentPosition ?: -1L
            }
            ui.waitUntil(10000) { position() >= 0 }
            Assert.assertTrue("Player should start at the stored time", position() >= 4000)
            ui.waitUntil(5000) { position() > 4200 }
            ui.onNodeWithText("‹ Library").performClick()
            ui.onNodeWithText(title).assertIsDisplayed()
            ui.waitUntil(5000) { copy.resumeAt() > 4200 }
            val saved = copy.resumeAt()
            ui.onNodeWithText(title).performClick()
            ui.waitUntil(10000) { position() >= 0 }
            Assert.assertTrue(position() >= saved)
            ui.runOnUiThread { checkNotNull(player(window.decorView)).seekTo(9600) }
            ui.waitUntil(5000) { copy.resumeAt() == 0L }
        } finally {
            source.delete()
            source.parentFile!!.delete()
            copy.delete()
            copy.checkpoint(0)
        }
    }
}
