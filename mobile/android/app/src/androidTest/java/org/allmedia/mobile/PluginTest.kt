package org.allmedia.mobile

import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.*

class PluginTest {
    @Test fun offlineModels() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val input = File(context.cacheDir, "fixture")
        Assume.assumeTrue(input.isDirectory)
        val root = File(context.cacheDir, "test-voices")
        val wav = File(context.cacheDir, "test.wav")
        val model = File(context.cacheDir, "test.gguf")
        try {
            check(Kokoro.available && LocalModel.available)
            for (pack in listOf("multi", "pt")) {
                File(input, "$pack.amvoice").inputStream().use { installPack(it, root) }
            }
            for (index in listOf(0, 2, 3, 6)) {
                checkNotNull(Kokoro.label(root.path, index))
                val next = Kokoro.render(root.path, index, 1f, "Olá, Kokoro!".toByteArray(), 0, wav.path)
                Assert.assertEquals(0, next)
                Assert.assertTrue(wav.length() > 2000)
                wav.delete()
            }
            Kokoro.release()
            File(input, "model.gguf").inputStream().use { installPack(it, model, true) }
            val prompt = Core.request("prompt", "pt", "How do I listen to a book?")
            val text = LocalModel.answer(model.path, prompt.toByteArray())?.decodeToString()
            Assert.assertFalse(text.isNullOrBlank())
            android.util.Log.i("PluginTest", "Fixture answer: $text")
        } finally {
            Kokoro.release()
            root.deleteRecursively()
            model.delete()
            wav.delete()
        }
    }
}
