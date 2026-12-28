package org.allmedia.mobile

import android.content.*
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.*
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.FileProvider
import androidx.media3.common.*
import androidx.media3.ui.PlayerView
import kotlinx.coroutines.*
import java.io.File

private val filters = linkedMapOf("All" to "", "Books" to "book", "Films" to "movie",
    "TV" to "series", "Music" to "music")

class MainActivity : ComponentActivity() {
    private val storage by lazy { Storage(this) }
    private val library get() = storage.library

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContent {
            MaterialTheme(colorScheme = if (isSystemInDarkTheme()) darkColorScheme() else lightColorScheme()) {
                Surface(Modifier.fillMaxSize()) { Library() }
            }
        }
    }

    @Composable
    private fun Library() {
        var files by remember { mutableStateOf(listOf<File>()) }
        var query by rememberSaveable { mutableStateOf("") }
        var category by rememberSaveable { mutableStateOf("") }
        var selected by rememberSaveable { mutableStateOf<String?>(null) }
        var busy by remember { mutableStateOf(false) }
        var message by remember { mutableStateOf<String?>(null) }
        val player = rememberPlayer(this) { message = it }
        val scope = rememberCoroutineScope()
        suspend fun refresh() {
            files = withContext(Dispatchers.IO) {
                library.listFiles().orEmpty().filter { it.isFile && !it.isHidden }.sortedBy { it.name.lowercase() }
            }
        }
        LaunchedEffect(Unit) { refresh() }
        val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
            scope.launch {
                busy = true
                val skipped = withContext(Dispatchers.IO) {
                    uris.count { runCatching { storage.copyDocument(it) }.isFailure }
                }
                refresh()
                busy = false
                if (skipped > 0) message = "$skipped skipped: duplicate, unsupported or unavailable files."
            }
        }
        val active = selected?.let { File(library, it) }
        fun close() {
            if (active != null && Core.request("kind", active.name) != "book") player?.stop()
            selected = null
        }
        BackHandler(active != null) { close() }
        Column(Modifier.safeDrawingPadding().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            message?.let { TextButton(onClick = { message = null }) { Text("$it  Dismiss") } }
            if (active != null) {
                TextButton(onClick = { close() }) { Text("‹ Library") }
                Text(active.nameWithoutExtension, style = MaterialTheme.typography.titleLarge)
                if (active.extension.equals("epub", true)) {
                    Reader(active)
                } else {
                    AndroidView(factory = { PlayerView(it) }, modifier = Modifier.fillMaxSize(),
                        update = { it.player = player })
                }
            } else {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("Library", style = MaterialTheme.typography.headlineLarge)
                    Button(enabled = !busy, onClick = { picker.launch(arrayOf("*/*")) }) { Text("Import") }
                }
                if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
                OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth(), singleLine = true,
                    placeholder = { Text("Search your library") })
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    filters.forEach { (label, kind) ->
                        FilterChip(category == kind, { category = kind }, { Text(label) })
                    }
                }
                val results = remember(files, query, category) {
                    files.filter { (category.isEmpty() || Core.request("kind", it.name) == category) &&
                        Core.request("match", it.nameWithoutExtension, query) == "yes" }
                }
                if (results.isEmpty()) Text(if (files.isEmpty()) "Import books, music or videos to keep a copy offline." else "No matches")
                LazyColumn {
                    items(results, key = { it.name }) { file ->
                        ListItem(headlineContent = { Text(file.nameWithoutExtension) },
                            supportingContent = { Text(file.extension.uppercase()) },
                            trailingContent = {
                                TextButton(onClick = {
                                    if (file.delete()) files = files - file else message = "Could not remove copy."
                                }) { Text("Remove") }
                            }, modifier = Modifier.clickable {
                                when {
                                    file.extension.equals("pdf", true) -> {
                                        val uri = FileProvider.getUriForFile(this@MainActivity, "$packageName.files", file)
                                        runCatching {
                                            startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/pdf")
                                                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
                                        }.onFailure { message = "Install a PDF viewer to open this book." }
                                    }
                                    file.extension.equals("epub", true) -> selected = file.name
                                    player == null -> message = "Player is starting. Try again."
                                    else -> {
                                        player?.apply {
                                            setMediaItem(MediaItem.fromUri(Uri.fromFile(file)))
                                            prepare()
                                            play()
                                        }
                                        selected = file.name
                                    }
                                }
                            })
                    }
                }
            }
        }
    }
}
