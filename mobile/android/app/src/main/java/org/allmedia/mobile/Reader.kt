package org.allmedia.mobile

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.background
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.*
import org.json.JSONArray
import java.io.File

@Composable
fun Reader(active: File) {
    val paragraphs by produceState<List<String>?>(null, active) {
        value = withContext(Dispatchers.IO) {
            runCatching {
                val data = JSONArray(Core.request("epub", active.path))
                List(data.length()) { data.getString(it) }
            }.getOrDefault(emptyList())
        }
    }
    when {
        paragraphs == null -> CircularProgressIndicator()
        paragraphs.isNullOrEmpty() -> Text("Cannot read this EPUB. Try a smaller, unencrypted book.")
        else -> {
            val lines = paragraphs.orEmpty()
            val initial = remember(active) { active.resumeAt().coerceIn(0, lines.lastIndex.toLong()).toInt() }
            val state = rememberLazyListState(initial)
            var spoken by remember { mutableStateOf<Int?>(null) }
            if (Kokoro.available) {
                SpeechControls(Kokoro, lines, state.firstVisibleItemIndex) { spoken = it }
                LaunchedEffect(spoken) { spoken?.let { state.scrollToItem(it) } }
            }
            LaunchedEffect(active, state) {
                snapshotFlow { spoken ?: state.firstVisibleItemIndex }.collect { index ->
                    withContext(Dispatchers.IO) { active.checkpoint(index.toLong()) }
                }
            }
            LazyColumn(state = state, verticalArrangement = Arrangement.spacedBy(14.dp)) {
                itemsIndexed(lines) { i, line ->
                    val color = if (spoken == i) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent
                    Text(line, Modifier.background(color), style = MaterialTheme.typography.bodyLarge)
                }
            }
        }
    }
}
