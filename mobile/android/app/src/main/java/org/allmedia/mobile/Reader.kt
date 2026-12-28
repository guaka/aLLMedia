package org.allmedia.mobile

import androidx.compose.foundation.layout.Arrangement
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
        else -> LazyColumn(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            items(paragraphs.orEmpty()) { Text(it, style = MaterialTheme.typography.bodyLarge) }
        }
    }
}
