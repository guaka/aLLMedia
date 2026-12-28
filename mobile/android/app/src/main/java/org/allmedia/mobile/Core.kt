package org.allmedia.mobile

import java.io.File
import org.json.JSONArray

object Core {
    init { System.loadLibrary("allmedia") }
    external fun request(op: String, value: String, query: String = ""): String
    val categories by lazy {
        val data = JSONArray(request("categories", ""))
        List(data.length()) { data.getJSONArray(it).let { row -> row.getString(0) to row.getString(1) } }
    }
}

fun File.resumeAt() = Core.request("resume", path).toLongOrNull() ?: 0L
fun File.checkpoint(position: Long) = Core.request("save", path, position.toString()) == "yes"
