package com.octospoon.app

object OctoNative {
    init {
        System.loadLibrary("octo_android")
    }

    external fun init()
    external fun hostArch(): String
    external fun inspectApk(path: String): String
    external fun needsTranslation(path: String): Boolean
    external fun memoryLimitBytes(): Long
}
