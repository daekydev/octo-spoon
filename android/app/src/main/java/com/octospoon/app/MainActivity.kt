package com.octospoon.app

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.widget.Button
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity() {
    private lateinit var status: TextView

    private val picker = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        uri?.let { handleApk(it) }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        OctoNative.init()
        setContentView(R.layout.activity_main)
        status = findViewById(R.id.status)
        findViewById<Button>(R.id.pickButton).setOnClickListener {
            picker.launch(arrayOf("application/vnd.android.package-archive", "application/zip"))
        }
        status.text = "Host arch: ${OctoNative.hostArch()}\nMemory limit: ${OctoNative.memoryLimitBytes()} bytes"
    }

    private fun handleApk(uri: Uri) {
        // Copy to cache to get a real path
        val file = java.io.File(cacheDir, "picked.apk")
        contentResolver.openInputStream(uri)?.use { input ->
            file.outputStream().use { out -> input.copyTo(out) }
        }
        val info = OctoNative.inspectApk(file.absolutePath)
        val needs = OctoNative.needsTranslation(file.absolutePath)
        status.text = "$info\nneedsTranslation=$needs\n\n" +
            "Note: on a true 32-bit kernel, 64-bit guest code cannot run natively. " +
            "OctoSpoon uses a pluggable translator (see docs/ARCHITECTURE.md)."
    }
}
