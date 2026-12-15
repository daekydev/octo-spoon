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

    private val apkPicker = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        uri?.let { handleApk(it) }
    }
    private val elfPicker = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        uri?.let { handleElf(it) }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        OctoNative.init()
        setContentView(R.layout.activity_main)
        status = findViewById(R.id.status)
        findViewById<Button>(R.id.pickButton).setOnClickListener {
            apkPicker.launch(arrayOf("application/vnd.android.package-archive", "application/zip"))
        }
        findViewById<Button>(R.id.runElfButton).setOnClickListener {
            elfPicker.launch(arrayOf("*/*"))
        }
        status.text = "Host arch: ${OctoNative.hostArch()}\nMemory limit: ${OctoNative.memoryLimitBytes()} bytes"
    }

    private fun handleApk(uri: Uri) {
        val file = java.io.File(cacheDir, "picked.apk")
        contentResolver.openInputStream(uri)?.use { input ->
            file.outputStream().use { out -> input.copyTo(out) }
        }
        val info = OctoNative.inspectApk(file.absolutePath)
        val compat = OctoNative.compatibility(file.absolutePath)
        val needs = OctoNative.needsTranslation(file.absolutePath)
        status.text = "$info\ncompatibility=$compat\nneedsTranslation=$needs"
    }

    private fun handleElf(uri: Uri) {
        val file = java.io.File(cacheDir, "picked.elf")
        contentResolver.openInputStream(uri)?.use { input ->
            file.outputStream().use { out -> input.copyTo(out) }
        }
        status.text = "Running ELF...\n" + OctoNative.runElf(file.absolutePath)
    }
}
