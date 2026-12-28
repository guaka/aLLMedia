package org.allmedia.mobile

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File

class Storage(context: Context) {
    private val contentResolver = context.contentResolver
    val library by lazy { File(context.filesDir, "Library").apply { mkdirs() } }

    fun copyDocument(uri: Uri) {
        val name = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: error("Missing filename")
        require(Core.request("kind", name).isNotEmpty())
        val target = File(library, name)
        require(!target.exists())
        val temp = File.createTempFile(".import", null, library)
        try {
            checkNotNull(contentResolver.openInputStream(uri)).use { input ->
                temp.outputStream().use { input.copyTo(it) }
            }
            java.nio.file.Files.move(temp.toPath(), target.toPath())
        } finally { temp.delete() }
    }

}
