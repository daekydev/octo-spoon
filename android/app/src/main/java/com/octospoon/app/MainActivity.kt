package com.octospoon.app

import android.content.Intent
import android.net.Uri
import android.os.Build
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
        findViewById<Button>(R.id.shortcutButton).setOnClickListener {
            createShortcut()
        }
        findViewById<Button>(R.id.vmButton).setOnClickListener {
            launchVm()
        }
        handleIncomingIntent(intent)
        refreshStatus()
    }

    private fun handleApk(uri: Uri) {
        val file = java.io.File(cacheDir, "picked.apk")
        contentResolver.openInputStream(uri)?.use { input ->
            file.outputStream().use { out -> input.copyTo(out) }
        }
        selectedApkPath = file.absolutePath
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

    private var selectedApkPath: String? = null

    private fun handleIncomingIntent(i: Intent?) {
        val path = i?.getStringExtra("apkPath")
        if (path != null) {
            selectedApkPath = path
            try {
                val info = OctoNative.inspectApk(path)
                val compat = OctoNative.compatibility(path)
                val needs = OctoNative.needsTranslation(path)
                status.text = "$info\ncompatibility=$compat\nneedsTranslation=$needs"
                // Shortcut launch: run the selected app in the VM automatically.
                if (i?.action == Intent.ACTION_VIEW) {
                    launchVm()
                }
            } catch (e: Exception) {
                status.text = "Error: ${e.message}"
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIncomingIntent(intent)
    }

    private fun createShortcut() {
        if (Build.VERSION.SDK_INT < 25) {
            status.text = "Pinned shortcuts need Android 7.1 or newer."
            return
        }
        val path = selectedApkPath
        if (path == null) {
            status.text = "Pick an APK first, then create a shortcut."
            return
        }
        val sm = getSystemService(android.content.pm.ShortcutManager::class.java)
        if (sm == null || !sm.isRequestPinShortcutSupported) {
            status.text = "Pinned shortcuts are not supported on this launcher."
            return
        }
        val intent = Intent(this, MainActivity::class.java).apply {
            action = Intent.ACTION_VIEW
            putExtra("apkPath", path)
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val shortcut = android.content.pm.ShortcutInfo.Builder(this, "octo_$path")
            .setShortLabel(java.io.File(path).name)
            .setIntent(intent)
            .build()
        sm.requestPinShortcut(shortcut, null)
        status.text = "Shortcut requested. Accept it on the home screen.\n" +
            "Opening it runs the app through OctoSpoon."
    }

    private fun findQemu(): String? {
        val candidates = listOf(
            java.io.File(filesDir, "qemu-system-aarch64"),
            java.io.File("/data/data/com.octospoon.app/files/qemu-system-aarch64"),
            java.io.File("/data/data/com.termux/files/usr/bin/qemu-system-aarch64"),
            java.io.File("/system/bin/qemu-system-aarch64"),
            java.io.File("/usr/bin/qemu-system-aarch64"),
            java.io.File("/data/local/tmp/qemu-system-aarch64")
        )
        // extract bundled asset if present
        try {
            assets.open("qemu-system-aarch64").use { input ->
                val out = java.io.File(filesDir, "qemu-system-aarch64")
                out.outputStream().use { o -> input.copyTo(o) }
                out.setExecutable(true)
            }
        } catch (_: Exception) { }
        for (f in candidates) {
            if (f.exists() && f.canExecute()) return f.absolutePath
        }
        return null
    }

    private fun launchVm() {
        val guestImage = "/data/local/tmp/android-arm64.img"
        val apk = selectedApkPath ?: ""
        val cmd = OctoNative.qemuCommand(guestImage, apk, 512)
        val qemu = findQemu()
        if (qemu == null) {
            status.text = "QEMU not found.\n" +
                "A 32-bit kernel cannot run 64-bit code natively; OctoSpoon needs QEMU 9.\n" +
                "Install Termux, then run:\n" +
                "  pkg install tur-repo\n" +
                "  pkg install qemu-system-x86-64-9\n" +
                "This provides qemu-system-aarch64 for 32-bit hosts.\n" +
                "Or place a qemu-system-aarch64 binary in ${filesDir.absolutePath}."
            return
        }
        val fullCmd = cmd.replaceFirst("qemu-system-aarch64", qemu)
        status.text = "VM command:\n$fullCmd\n\nLaunching..."
        Thread {
            try {
                val proc = Runtime.getRuntime().exec(arrayOf("sh", "-c", fullCmd))
                val out = proc.inputStream.bufferedReader().readText()
                val err = proc.errorStream.bufferedReader().readText()
                runOnUiThread {
                    status.text = "VM stdout:\n$out\nVM stderr:\n$err"
                }
            } catch (e: Exception) {
                runOnUiThread { status.text = "VM launch error: ${e.message}" }
            }
        }.start()
    }
}

