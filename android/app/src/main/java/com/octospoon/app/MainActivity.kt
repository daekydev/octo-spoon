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
        findViewById<Button>(R.id.shizukuButton).setOnClickListener {
            openShizuku()
        }
        refreshStatus()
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

    private fun refreshStatus() {
        val shizuku = isShizukuInstalled()
        status.text = "Host arch: ${OctoNative.hostArch()}\n" +
            "Memory limit: ${OctoNative.memoryLimitBytes()} bytes\n" +
            "Shizuku: ${if (shizuku) "installed" else "not installed"}\n" +
            "Note: a 32-bit kernel cannot run 64-bit native code; " +
            "Shizuku does not change kernel bitness."
    }

    private fun isShizukuInstalled(): Boolean {
        return try {
            packageManager.getPackageInfo("moe.shizuku.privileged.api", 0)
            true
        } catch (e: Exception) {
            false
        }
    }

    private fun openShizuku() {
        val intent = packageManager.getLaunchIntentForPackage("moe.shizuku.privileged.api")
        if (intent != null) {
            startActivity(intent)
        } else {
            status.text = "Shizuku is not installed. Install it from the Play Store / GitHub, " +
                "then start it via Wireless debugging, and try again."
        }
    }
}
