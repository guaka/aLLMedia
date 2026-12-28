package org.allmedia.mobile

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.*
import java.io.File

internal object LocalModel {
    val available by lazy {
        try { System.loadLibrary("assistant"); true } catch (_: UnsatisfiedLinkError) { false }
    }
    external fun answer(model: String, prompt: ByteArray): ByteArray?
}

@Composable
fun Assistant() {
    var show by remember { mutableStateOf(false) }
    TextButton(onClick = { show = true }) { Text("Help") }
    if (!show) return
    val context = LocalContext.current
    val model = File(context.noBackupFilesDir, "assistant.gguf")
    val root = File(context.noBackupFilesDir, "Kokoro")
    val state = when {
        !Kokoro.available -> "off"
        File(root, "pt/pt.onnx").isFile -> "pt"
        File(root, "model.int8.onnx").isFile -> "multi"
        else -> "empty"
    }
    var question by remember { mutableStateOf("") }
    var reply by remember { mutableStateOf(Core.request("help", state)) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    fun run(action: () -> String) {
        busy = true
        scope.launch {
            reply = withContext(Dispatchers.IO) { runCatching(action).getOrDefault("Could not complete the request.") }
            busy = false
        }
    }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) run {
            checkNotNull(context.contentResolver.openInputStream(uri)).use { installPack(it, model, true) }
        }
    }
    AlertDialog(onDismissRequest = { show = false }, title = { Text("Local assistant") }, text = {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            Text(reply)
            if (busy) LinearProgressIndicator()
            OutlinedTextField(question, { question = it.take(160) }, enabled = !busy, label = { Text("Ask about the app") })
            if (LocalModel.available) TextButton(enabled = !busy, onClick = {
                if (model.exists()) run { check(model.delete()); "Qwen removed" }
                else picker.launch(arrayOf("*/*"))
            }) { Text(if (model.exists()) "Remove Qwen" else "Import Qwen3 0.6B GGUF") }
            Text(if (LocalModel.available && model.exists()) "On-device Qwen · Answers may be inaccurate" else "Offline guide · No model loaded")
        }
    }, confirmButton = {
        TextButton(enabled = !busy && question.isNotBlank(), onClick = {
            run {
                val prompt = Core.request("prompt", state, question)
                val answer = if (LocalModel.available && model.exists() && prompt.isNotEmpty())
                    LocalModel.answer(model.path, prompt.toByteArray())?.decodeToString()?.trim() else null
                answer?.takeIf { it.isNotBlank() } ?: Core.request("help", state, question)
            }
        }) { Text("Ask") }
    }, dismissButton = { TextButton(onClick = { show = false }) { Text("Close") } })
}
