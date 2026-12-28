package org.allmedia.mobile

object Core {
    init { System.loadLibrary("allmedia") }
    external fun request(op: String, value: String, query: String = ""): String
}
