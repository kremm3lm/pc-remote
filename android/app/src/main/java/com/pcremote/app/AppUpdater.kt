package com.pcremote.app

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import okhttp3.Call
import okhttp3.Callback
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.TimeUnit

/**
 * In-app updater for the Android app.
 *
 * It reads `/updates/android/latest.json` from the free PC Remote relay
 * Worker, compares `version_code` with the installed package, downloads the
 * APK into the app's private cache while hashing it, verifies the SHA-256 from
 * the manifest and hands the file to the system installer through
 * [UpdateFileProvider]. No GitHub visit and no external download manager.
 */
class AppUpdater(context: Context) {

    private val appContext = context.applicationContext
    private val handler = Handler(Looper.getMainLooper())
    private val client: OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(10, TimeUnit.SECONDS)
        .readTimeout(60, TimeUnit.SECONDS)
        .writeTimeout(15, TimeUnit.SECONDS)
        .followRedirects(true)
        .retryOnConnectionFailure(true)
        .build()

    @Volatile
    private var generation = 0
    private var call: Call? = null

    /** Called on the main thread whenever [state] changes. */
    var onStateChanged: ((State) -> Unit)? = null

    /** Latest update state; always read/written on the main thread. */
    var state: State = State.Idle
        private set

    enum class InstallResult {
        /** The system installer was opened. */
        STARTED,
        /** The user must allow "install unknown apps" first; settings were opened. */
        NEEDS_PERMISSION,
        FAILED,
    }

    sealed class State {
        object Idle : State()
        object Checking : State()
        data class UpToDate(val version: String) : State()
        data class Downloading(val release: Release, val percent: Int) : State()
        data class Ready(val release: Release, val file: File) : State()
        data class Failed(val message: String) : State()
    }

    data class Release(
        val version: String,
        val versionCode: Int,
        val downloadUrl: HttpUrl,
        val sha256: String,
        val size: Long,
        val notes: String,
    )

    val isBusy: Boolean
        get() = state is State.Checking || state is State.Downloading

    /** Stops the current download and detaches the UI callback (activity teardown). */
    fun cancel() {
        generation++
        call?.cancel()
        call = null
        onStateChanged = null
    }

    /** Forgets the previous result and restarts the whole flow. */
    fun start() {
        if (isBusy) return
        call?.cancel()
        val gen = ++generation
        publish(State.Checking)
        val request = Request.Builder()
            .url(latestUrl)
            .header("Cache-Control", "no-cache")
            .get()
            .build()
        val manifestCall = client.newCall(request)
        call = manifestCall
        manifestCall.enqueue(object : Callback {
            override fun onFailure(call: Call, e: IOException) {
                if (call.isCanceled()) return
                postIfCurrent(gen) {
                    publish(State.Failed(e.message ?: "Could not reach the update server"))
                }
            }

            override fun onResponse(call: Call, response: Response) {
                var failure: String? = null
                var release: Release? = null
                response.use { res ->
                    if (!res.isSuccessful) {
                        failure = "Update server returned HTTP ${res.code}"
                    } else {
                        try {
                            val text = res.body?.string().orEmpty()
                            release = parseRelease(text, latestUrl)
                        } catch (e: Exception) {
                            failure = e.message ?: "Invalid update manifest"
                        }
                    }
                }
                val parsed = release
                val error = failure
                postIfCurrent(gen) {
                    if (parsed == null) {
                        publish(State.Failed(error ?: "Invalid update manifest"))
                    } else if (parsed.versionCode <= currentVersionCode()) {
                        publish(State.UpToDate(currentVersionName()))
                    } else {
                        startDownload(parsed, gen)
                    }
                }
            }
        })
    }

    fun canInstallNow(): Boolean = appContext.packageManager.canRequestPackageInstalls()

    /**
     * Opens the system installer for a verified download. When the "install
     * unknown apps" permission is still missing, opens that settings page
     * instead and returns [InstallResult.NEEDS_PERMISSION].
     */
    fun installReady(activity: Activity): InstallResult {
        val ready = state as? State.Ready ?: return InstallResult.FAILED
        val file = ready.file
        if (!file.isFile || file.length() <= 0L) {
            publish(State.Failed("The downloaded update is missing"))
            return InstallResult.FAILED
        }
        if (!canInstallNow()) {
            if (openInstallPermissionSettings(activity)) {
                return InstallResult.NEEDS_PERMISSION
            }
            publish(State.Failed("Allow installing unknown apps in Settings, then tap again"))
            return InstallResult.FAILED
        }
        return try {
            val uri = Uri.Builder()
                .scheme("content")
                .authority(UpdateFileProvider.AUTHORITY)
                .appendPath(file.name)
                .build()
            val intent = Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, UpdateFileProvider.APK_MIME)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
            InstallResult.STARTED
        } catch (e: ActivityNotFoundException) {
            publish(State.Failed("No app installer was found on this phone"))
            InstallResult.FAILED
        } catch (e: SecurityException) {
            publish(State.Failed("Could not open the installer"))
            InstallResult.FAILED
        }
    }

    private fun startDownload(release: Release, gen: Int) {
        publish(State.Downloading(release, 0))
        val dir = File(appContext.cacheDir, UPDATES_DIR)
        if (!dir.exists() && !dir.mkdirs()) {
            publish(State.Failed("Could not create the update folder"))
            return
        }
        // Keep the cache tidy: only the build being installed is ever needed.
        dir.listFiles()?.forEach { it.delete() }
        val target = File(dir, apkName(release.versionCode))
        val part = File(dir, "${apkName(release.versionCode)}.part")
        val request = Request.Builder()
            .url(release.downloadUrl)
            .header("Cache-Control", "no-cache")
            .get()
            .build()
        val downloadCall = client.newCall(request)
        call = downloadCall
        downloadCall.enqueue(object : Callback {
            override fun onFailure(call: Call, e: IOException) {
                if (call.isCanceled()) return
                part.delete()
                postIfCurrent(gen) {
                    publish(State.Failed(e.message ?: "Download failed"))
                }
            }

            override fun onResponse(call: Call, response: Response) {
                response.use { res ->
                    try {
                        if (!res.isSuccessful) {
                            throw IOException("Update download returned HTTP ${res.code}")
                        }
                        val body = res.body ?: throw IOException("Empty update download")
                        val declared = body.contentLength()
                        if (declared > MAX_APK_BYTES) throw IOException("Update is too large")
                        if (release.size > 0 && declared > 0 && declared != release.size) {
                            throw IOException("Update size mismatch")
                        }
                        val digest = MessageDigest.getInstance("SHA-256")
                        var total = 0L
                        var lastPercent = -1
                        FileOutputStream(part).use { out ->
                            body.byteStream().use { input ->
                                val buffer = ByteArray(16 * 1024)
                                while (true) {
                                    if (call.isCanceled()) throw IOException("Cancelled")
                                    val read = input.read(buffer)
                                    if (read < 0) break
                                    total += read
                                    if (total > MAX_APK_BYTES) throw IOException("Update is too large")
                                    if (release.size > 0 && total > release.size) {
                                        throw IOException("Update is larger than expected")
                                    }
                                    out.write(buffer, 0, read)
                                    digest.update(buffer, 0, read)
                                    if (release.size > 0) {
                                        val percent = ((total * 100) / release.size).toInt().coerceIn(0, 100)
                                        if (percent != lastPercent) {
                                            lastPercent = percent
                                            postIfCurrent(gen) {
                                                if (state is State.Downloading) {
                                                    publish(State.Downloading(release, percent))
                                                }
                                            }
                                        }
                                    }
                                }
                                out.flush()
                            }
                        }
                        if (release.size > 0 && total != release.size) {
                            throw IOException("Update size mismatch")
                        }
                        val actual = digest.digest().joinToString("") { "%02x".format(it.toInt() and 0xff) }
                        if (actual != release.sha256) {
                            throw IOException("Update checksum mismatch")
                        }
                        if (target.exists()) target.delete()
                        if (!part.renameTo(target)) {
                            throw IOException("Could not save the update")
                        }
                        postIfCurrent(gen) {
                            publish(State.Ready(release, target))
                        }
                    } catch (e: Exception) {
                        part.delete()
                        if (call.isCanceled()) return
                        val message = e.message ?: "Download failed"
                        postIfCurrent(gen) {
                            publish(State.Failed(message))
                        }
                    }
                }
            }
        })
    }

    private fun publish(next: State) {
        state = next
        onStateChanged?.invoke(next)
    }

    private fun postIfCurrent(gen: Int, block: () -> Unit) {
        handler.post {
            if (gen == generation) block()
        }
    }

    private fun openInstallPermissionSettings(activity: Activity): Boolean {
        val appUri = Uri.parse("package:${appContext.packageName}")
        val candidates = listOf(
            Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, appUri),
            Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, appUri),
        )
        for (intent in candidates) {
            try {
                activity.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                return true
            } catch (e: ActivityNotFoundException) {
                // try the next settings screen
            } catch (e: SecurityException) {
                // try the next settings screen
            }
        }
        return false
    }

    private fun currentVersionCode(): Int = try {
        val info = appContext.packageManager.getPackageInfo(appContext.packageName, 0)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            info.longVersionCode.toInt()
        } else {
            @Suppress("DEPRECATION")
            info.versionCode
        }
    } catch (e: Exception) {
        0
    }

    private fun currentVersionName(): String = try {
        appContext.packageManager.getPackageInfo(appContext.packageName, 0).versionName.orEmpty()
    } catch (e: Exception) {
        ""
    }

    companion object {
        const val UPDATES_DIR = "updates"
        const val MAX_APK_BYTES = 32L * 1024 * 1024

        /** Public relay Worker; the same host serves `/updates/android/...`. */
        const val DEFAULT_UPDATE_BASE = "https://pc-remote-relay.pc-remote-relay.workers.dev/updates"

        val latestUrl: HttpUrl =
            "$DEFAULT_UPDATE_BASE/android/latest.json".toHttpUrlOrNull()
                ?: error("Invalid built-in update URL")

        fun apkName(versionCode: Int): String = "PC-Remote-$versionCode.apk"

        /** Updates must travel over HTTPS; plain HTTP only for loopback tests. */
        fun isAllowedUpdateUrl(url: HttpUrl): Boolean {
            if (url.username.isNotEmpty() || url.password.isNotEmpty()) return false
            if (url.scheme == "https") return true
            if (url.scheme != "http") return false
            val host = url.host.lowercase(Locale.US)
            return host == "localhost" || host == "127.0.0.1" || host == "::1"
        }

        fun parseRelease(json: String, manifestUrl: HttpUrl = latestUrl): Release {
            val obj = JSONObject(json)
            val version = obj.optString("version").trim().trimStart('v', 'V')
            val versionCode = obj.optInt("version_code", 0)
            if (versionCode <= 0) throw IllegalArgumentException("Update manifest has an invalid version code")
            val sha256 = obj.optString("sha256").trim().lowercase(Locale.US)
            if (sha256.length != 64 || !sha256.all { it in '0'..'9' || it in 'a'..'f' }) {
                throw IllegalArgumentException("Update manifest has an invalid sha256")
            }
            val size = obj.optLong("size", 0L)
            if (size < 0 || size > MAX_APK_BYTES) throw IllegalArgumentException("Update is too large")
            val rawUrl = obj.optString("url").trim()
            if (rawUrl.isEmpty()) throw IllegalArgumentException("Update manifest has no download URL")
            val downloadUrl = manifestUrl.resolve(rawUrl)
                ?: throw IllegalArgumentException("Invalid update download URL")
            if (!isAllowedUpdateUrl(downloadUrl)) {
                throw IllegalArgumentException("Update download must use HTTPS")
            }
            return Release(
                version = version.ifBlank { "code $versionCode" },
                versionCode = versionCode,
                downloadUrl = downloadUrl,
                sha256 = sha256,
                size = size,
                notes = obj.optString("notes"),
            )
        }
    }
}
