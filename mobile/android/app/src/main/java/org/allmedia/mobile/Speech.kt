package org.allmedia.mobile

import android.media.AudioAttributes
import android.media.MediaPlayer
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.first
import java.io.File
import java.util.concurrent.Executors
import kotlin.coroutines.resume

internal interface SpeechProvider {
    fun label(root: String, index: Int): String?
    fun render(root: String, index: Int, speed: Float, text: ByteArray, offset: Int, output: String): Int
    fun release()
}

internal object Kokoro : SpeechProvider {
    val available by lazy {
        try { System.loadLibrary("speech"); true } catch (_: UnsatisfiedLinkError) { false }
    }
    external override fun label(root: String, index: Int): String?
    external override fun render(root: String, index: Int, speed: Float, text: ByteArray, offset: Int, output: String): Int
    external override fun release()
}

// All model changes, inference and teardown run on one worker, even when
// leaving the reader while a phrase is still being synthesized.
private val worker by lazy { Executors.newSingleThreadExecutor().asCoroutineDispatcher() }

internal fun installPack(input: java.io.InputStream, root: File, model: Boolean = false): String {
    val temp = File.createTempFile("voice", ".part", root.parentFile)
    try {
        temp.outputStream().use { out ->
            val buffer = ByteArray(65536)
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                require(out.channel.position() + count <= if (model) 396705472L else 350000000L)
                out.write(buffer, 0, count)
            }
        }
        return Core.request(if (model) "installModel" else "installVoice", temp.path, root.path)
    } finally { temp.delete() }
}

private suspend fun play(player: MediaPlayer, file: File) {
    player.reset()
    player.setAudioAttributes(AudioAttributes.Builder().setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
    player.setDataSource(file.path)
    player.prepare()
    suspendCancellableCoroutine<Unit> { done ->
        player.setOnCompletionListener { if (done.isActive) done.resume(Unit) }
        player.setOnErrorListener { _, _, _ ->
            if (done.isActive) done.resumeWith(Result.failure(IllegalStateException()))
            true
        }
        player.start()
    }
}

@Composable
internal fun SpeechControls(
    provider: SpeechProvider, lines: List<String>, start: Int, onParagraph: (Int?) -> Unit
) {
    val context = LocalContext.current
    val root = File(context.noBackupFilesDir, "Kokoro")
    val prefs = remember { context.getSharedPreferences("speech", 0) }
    var voice by remember { mutableIntStateOf(prefs.getInt("voice", 0)) }
    var speed by remember { mutableFloatStateOf(prefs.getFloat("speed", 1f)) }
    var menu by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var reading by remember { mutableStateOf<Job?>(null) }
    var paused by remember { mutableStateOf(false) }
    var audio by remember { mutableStateOf<MediaPlayer?>(null) }
    val scope = rememberCoroutineScope()
    val voices = remember(busy) { generateSequence(0) { it + 1 }.map { provider.label(root.path, it) }
        .takeWhile { it != null }.filterNotNull().toList() }
    val selected = if (voice in voices.indices) voice else 0
    fun change(action: () -> String) {
        busy = true
        scope.launch {
            message = withContext(worker) {
                provider.release()
                runCatching(action).getOrDefault("Could not change voice packs.")
            }
            busy = false
        }
    }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) change {
            checkNotNull(context.contentResolver.openInputStream(uri)).use { installPack(it, root) }
        }
    }
    DisposableEffect(provider) {
        onDispose { reading?.cancel(); worker.executor.execute { provider.release() } }
    }
    Row {
        TextButton(enabled = !busy && reading == null, onClick = { menu = true }) {
            Text(if (voices.isEmpty()) "Kokoro · Add voices" else "Voice · ${speed}×")
        }
        DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
            voices.forEachIndexed { index, label ->
                DropdownMenuItem(text = { Text(if (selected == index) "✓ $label" else label) }, onClick = {
                    voice = index
                    prefs.edit().putInt("voice", index).apply()
                    menu = false
                })
            }
            if (voices.isNotEmpty()) DropdownMenuItem(text = { Text("Speed: $speed×") }, onClick = {
                speed = if (speed >= 1.5f) .75f else speed + .25f
                prefs.edit().putFloat("speed", speed).apply()
            })
            DropdownMenuItem(text = { Text("Import .amvoice") }, onClick = {
                menu = false
                picker.launch(arrayOf("*/*"))
            })
            if (voices.isNotEmpty()) DropdownMenuItem(text = { Text("Remove voice packs") }, onClick = {
                menu = false
                change { check(root.deleteRecursively()); "Voices removed" }
            })
        }
        if (reading != null) {
            TextButton(onClick = {
                paused = !paused
                audio?.let { if (paused) it.pause() else it.start() }
            }) { Text(if (paused) "Resume" else "Pause") }
            TextButton(onClick = { reading?.cancel() }) { Text("Stop") }
        } else if (voices.isNotEmpty()) {
            Button(enabled = !busy, onClick = {
                paused = false
                message = ""
                reading = scope.launch {
                    val player = MediaPlayer()
                    val wav = File(context.cacheDir, "speech-${java.util.UUID.randomUUID()}.wav")
                    try {
                        for (index in start..lines.lastIndex) {
                            onParagraph(index)
                            val bytes = lines[index].toByteArray()
                            var offset = 0
                            do {
                                offset = withContext(worker) {
                                    provider.render(root.path, selected, speed, bytes, offset, wav.path)
                                }
                                check(offset >= 0)
                                snapshotFlow { paused }.first { !it }
                                audio = player
                                play(player, wav)
                                audio = null
                            } while (offset > 0)
                        }
                    } catch (cancelled: CancellationException) {
                        throw cancelled
                    } catch (_: Exception) {
                        message = "Kokoro could not read this paragraph."
                    } finally {
                        audio = null
                        player.release()
                        withContext(NonCancellable + worker) { wav.delete(); provider.release() }
                        onParagraph(null)
                        reading = null
                    }
                }
            }) { Text("Read aloud") }
        }
    }
    if (busy) LinearProgressIndicator()
    if (message.isNotEmpty()) Text(message)
}
