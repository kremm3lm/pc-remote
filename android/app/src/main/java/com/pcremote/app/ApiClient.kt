package com.pcremote.app

import okhttp3.Call
import okhttp3.Callback
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okio.BufferedSink
import org.json.JSONObject
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.URLEncoder
import java.util.concurrent.TimeUnit

class ApiException(val code: Int, message: String) : Exception(message) {
    val isUnauthorized: Boolean get() = code == 401
}

/** The picked phone file could not be opened or read (not a network error). */
class LocalIoException(message: String) : IOException(message)

interface ApiCallback<T> {
    fun onSuccess(value: T)
    fun onError(error: ApiException)
}

/**
 * Tiny REST client on top of the shared OkHttp instance. All callbacks are
 * delivered on OkHttp worker threads, so callers must post to the UI thread.
 */
class ApiClient(val baseUrl: String, val token: String) {

    fun getSystem(cb: ApiCallback<SystemInfo>) = get("/api/system", cb) { Models.parseSystem(JSONObject(it)) }

    fun getDisks(cb: ApiCallback<List<DiskInfo>>) = get("/api/disks", cb) { Models.parseDisks(JSONObject(it)) }

    fun getProcesses(sort: String, query: String, cb: ApiCallback<ProcessList>) {
        val url = (baseUrl + "/api/processes").toHttpUrlOrNull()?.newBuilder()
            ?.addQueryParameter("sort", sort)
            ?.addQueryParameter("limit", "150")
            ?.addQueryParameter("query", query)
            ?.build()
        if (url == null) {
            cb.onError(ApiException(0, "Invalid server URL"))
            return
        }
        val request = Request.Builder()
            .url(url)
            .header("X-Auth-Token", token)
            .get()
            .build()
        execute(request, cb) { Models.parseProcessList(JSONObject(it)) }
    }

    fun killProcess(pid: Int, cb: ApiCallback<String>) {
        post("/api/processes/$pid/kill", "{}", cb) { Models.parseKillMessage(JSONObject(it)) }
    }

    fun power(action: String, cb: ApiCallback<PowerResult>) {
        val body = JSONObject().put("action", action).toString()
        post("/api/power", body, cb) { Models.parsePower(JSONObject(it)) }
    }

    fun terminalExec(shell: String, command: String, cb: ApiCallback<TerminalExecResult>) {
        val body = JSONObject().put("shell", shell).put("command", command).toString()
        post("/api/terminal/exec", body, cb) { Models.parseTerminalExec(JSONObject(it)) }
    }

    fun terminalPoll(shell: String, offset: Long, cb: ApiCallback<TerminalPollResult>) {
        val url = (baseUrl + "/api/terminal/poll").toHttpUrlOrNull()?.newBuilder()
            ?.addQueryParameter("shell", shell)
            ?.addQueryParameter("offset", offset.toString())
            ?.build()
        if (url == null) {
            cb.onError(ApiException(0, "Invalid server URL"))
            return
        }
        val request = Request.Builder()
            .url(url)
            .header("X-Auth-Token", token)
            .get()
            .build()
        execute(request, cb) { Models.parseTerminalPoll(JSONObject(it)) }
    }

    fun terminalCancel(shell: String, cb: ApiCallback<Boolean>) {
        val body = JSONObject().put("shell", shell).toString()
        post("/api/terminal/cancel", body, cb) { JSONObject(it).optBoolean("cancelled", false) }
    }

    // ------------------------------------------------------- clipboard sync

    fun getClipboard(cb: ApiCallback<ClipboardState>) =
        get("/api/clipboard", cb) { Models.parseClipboard(JSONObject(it)) }

    fun setClipboard(text: String, cb: ApiCallback<ClipboardWriteResult>) {
        val body = JSONObject().put("text", text).toString()
        post("/api/clipboard", body, cb) { Models.parseClipboardWrite(JSONObject(it)) }
    }

    /** Sends Ctrl+V to the active window on the PC (PC clipboard). */
    fun remotePaste(cb: ApiCallback<RemotePasteResult>) =
        post("/api/remote/paste", "{}", cb) { Models.parseRemotePaste(JSONObject(it)) }

    /**
     * Quick paste from the phone: copies [text] onto the PC clipboard, sends
     * Ctrl+V to the active window and restores the previous PC clipboard.
     */
    fun pasteText(text: String, cb: ApiCallback<RemotePasteResult>) {
        val body = JSONObject().put("text", text).toString()
        post("/api/remote/text", body, cb) { Models.parseRemotePaste(JSONObject(it)) }
    }

    // ------------------------------------------------------- file transfer

    fun getFileRoots(cb: ApiCallback<FileRoots>) =
        get("/api/files/roots", cb) { Models.parseFileRoots(JSONObject(it)) }

    fun listFiles(path: String, cb: ApiCallback<FileListing>) {
        val url = (baseUrl + "/api/files/list").toHttpUrlOrNull()?.newBuilder()
            ?.addQueryParameter("path", path)
            ?.build()
        if (url == null) {
            cb.onError(ApiException(0, "Invalid server URL"))
            return
        }
        val request = Request.Builder()
            .url(url)
            .header("X-Auth-Token", token)
            .get()
            .build()
        execute(request, cb) { Models.parseFileListing(JSONObject(it)) }
    }

    fun deleteFile(path: String, cb: ApiCallback<DeleteResult>) {
        val body = JSONObject().put("path", path).put("confirm", true).toString()
        post("/api/files/delete", body, cb) { Models.parseDeleteResult(JSONObject(it)) }
    }

    fun renameFile(path: String, name: String, cb: ApiCallback<FileOpResult>) {
        val body = JSONObject().put("path", path).put("name", name).toString()
        post("/api/files/rename", body, cb) { Models.parseFileOpResult(JSONObject(it)) }
    }

    fun createFolder(dir: String, name: String, cb: ApiCallback<FileOpResult>) {
        val body = JSONObject().put("dir", dir).put("name", name).toString()
        post("/api/files/mkdir", body, cb) { Models.parseFileOpResult(JSONObject(it)) }
    }

    /**
     * Streams a PC image into [dest] for an in-app preview. The download is
     * aborted and [dest] removed when the body exceeds [maxBytes].
     */
    fun downloadPreview(
        path: String,
        dest: java.io.File,
        maxBytes: Long,
        cb: ApiCallback<Long>
    ): Call? {
        val url = (baseUrl + "/api/files/download").toHttpUrlOrNull()?.newBuilder()
            ?.addQueryParameter("path", path)
            ?.build()
        if (url == null) {
            cb.onError(ApiException(0, "Invalid server URL"))
            return null
        }
        val request = Request.Builder()
            .url(url)
            .header("X-Auth-Token", token)
            .get()
            .build()
        val call = transferClient.newCall(request)
        call.enqueue(object : Callback {
            override fun onFailure(call: Call, e: IOException) {
                dest.delete()
                cb.onError(ApiException(0, e.message ?: "Connection failed"))
            }

            override fun onResponse(call: Call, response: Response) {
                response.use { res ->
                    if (!res.isSuccessful) {
                        dest.delete()
                        cb.onError(parseHttpError(res.code, readBody(res)))
                        return
                    }
                    val body = res.body
                    if (body == null) {
                        dest.delete()
                        cb.onError(ApiException(0, "Empty response from agent"))
                        return
                    }
                    val length = res.header("Content-Length")?.toLongOrNull() ?: body.contentLength()
                    if (length > maxBytes) {
                        dest.delete()
                        cb.onError(ApiException(PREVIEW_TOO_LARGE_ERROR, "Image is too large to preview"))
                        return
                    }
                    var total = 0L
                    var tooLarge = false
                    try {
                        body.byteStream().use { input ->
                            dest.outputStream().use { out ->
                                val buffer = ByteArray(TRANSFER_BUFFER_BYTES)
                                while (true) {
                                    val read = input.read(buffer)
                                    if (read < 0) break
                                    if (read == 0) continue
                                    total += read
                                    if (total > maxBytes) {
                                        tooLarge = true
                                        break
                                    }
                                    out.write(buffer, 0, read)
                                }
                            }
                        }
                    } catch (e: IOException) {
                        dest.delete()
                        cb.onError(ApiException(0, e.message ?: "Connection failed"))
                        return
                    } catch (e: RuntimeException) {
                        dest.delete()
                        cb.onError(ApiException(LOCAL_IO_ERROR, e.message ?: "Could not save the preview"))
                        return
                    }
                    if (tooLarge) {
                        dest.delete()
                        cb.onError(ApiException(PREVIEW_TOO_LARGE_ERROR, "Image is too large to preview"))
                        return
                    }
                    cb.onSuccess(total)
                }
            }
        })
        return call
    }

    // ------------------------------------------------------------ displays

    fun getMonitors(cb: ApiCallback<MonitorList>) =
        get("/api/monitors", cb) { Models.parseMonitors(JSONObject(it)) }

    /**
     * Streams a PC file into the stream returned by [openSink]. Progress is
     * reported on the OkHttp worker thread at most once per 1% (or every
     * 256 KB when the size is unknown). Cancel the returned call to abort.
     */
    fun downloadFile(
        path: String,
        openSink: () -> OutputStream,
        onProgress: (sent: Long, total: Long) -> Unit,
        cb: ApiCallback<DownloadResult>
    ): Call? {
        val url = (baseUrl + "/api/files/download").toHttpUrlOrNull()?.newBuilder()
            ?.addQueryParameter("path", path)
            ?.build()
        if (url == null) {
            cb.onError(ApiException(0, "Invalid server URL"))
            return null
        }
        val request = Request.Builder()
            .url(url)
            .header("X-Auth-Token", token)
            .get()
            .build()
        val call = transferClient.newCall(request)
        call.enqueue(object : Callback {
            override fun onFailure(call: Call, e: IOException) {
                cb.onError(ApiException(0, e.message ?: "Connection failed"))
            }

            override fun onResponse(call: Call, response: Response) {
                response.use { res ->
                    if (!res.isSuccessful) {
                        cb.onError(parseHttpError(res.code, readBody(res)))
                        return
                    }
                    val body = res.body
                    if (body == null) {
                        cb.onError(ApiException(0, "Empty response from agent"))
                        return
                    }
                    val total = res.header("Content-Length")?.toLongOrNull() ?: body.contentLength()
                    val input = body.byteStream()
                    var sent = 0L
                    var lastPercent = -1
                    var lastReported = 0L
                    fun saveFailed(e: Exception) {
                        cb.onError(ApiException(LOCAL_IO_ERROR, e.message ?: "Could not save the file on the phone"))
                    }
                    val output = try {
                        openSink()
                    } catch (e: IOException) {
                        saveFailed(e)
                        return
                    } catch (e: RuntimeException) {
                        saveFailed(e)
                        return
                    }
                    try {
                        output.use { out ->
                            val buffer = ByteArray(TRANSFER_BUFFER_BYTES)
                            while (true) {
                                // Network errors bubble up to OkHttp's onFailure (code 0)
                                // instead of being reported as a phone storage error.
                                val read = try {
                                    input.read(buffer)
                                } catch (e: IOException) {
                                    cb.onError(ApiException(0, e.message ?: "Connection failed"))
                                    return
                                }
                                if (read < 0) break
                                if (read == 0) continue
                                try {
                                    out.write(buffer, 0, read)
                                } catch (e: IOException) {
                                    saveFailed(e)
                                    return
                                } catch (e: RuntimeException) {
                                    saveFailed(e)
                                    return
                                }
                                sent += read
                                if (total > 0) {
                                    val pct = ((sent * 100) / total).coerceIn(0, 100).toInt()
                                    if (pct != lastPercent) {
                                        lastPercent = pct
                                        onProgress(sent, total)
                                    }
                                } else if (sent - lastReported >= PROGRESS_STEP_BYTES) {
                                    lastReported = sent
                                    onProgress(sent, -1L)
                                }
                            }
                            try {
                                out.flush()
                            } catch (e: IOException) {
                                saveFailed(e)
                                return
                            } catch (e: RuntimeException) {
                                saveFailed(e)
                                return
                            }
                        }
                    } catch (e: IOException) {
                        // Closing the document (e.g. flushing to the provider) failed.
                        saveFailed(e)
                        return
                    } catch (e: RuntimeException) {
                        saveFailed(e)
                        return
                    }
                    onProgress(sent, total)
                    cb.onSuccess(DownloadResult(sent))
                }
            }
        })
        return call
    }

    /**
     * Uploads the stream returned by [openSource] to [dir]/[name]. The body
     * is streamed (never buffered in memory), so files of any size work.
     * Cancel the returned call to abort; the agent discards the partial file.
     */
    fun uploadFile(
        dir: String,
        name: String,
        overwrite: Boolean,
        size: Long,
        openSource: () -> InputStream,
        onProgress: (sent: Long, total: Long) -> Unit,
        cb: ApiCallback<UploadResult>
    ): Call? {
        val url = (baseUrl + "/api/files/upload").toHttpUrlOrNull()?.newBuilder()
            ?.addQueryParameter("dir", dir)
            ?.addQueryParameter("name", name)
            ?.addQueryParameter("overwrite", if (overwrite) "true" else "false")
            ?.build()
        if (url == null) {
            cb.onError(ApiException(0, "Invalid server URL"))
            return null
        }
        val length = if (size > 0) size else -1L
        val request = Request.Builder()
            .url(url)
            .header("X-Auth-Token", token)
            .post(StreamRequestBody(openSource, length, onProgress))
            .build()
        val call = transferClient.newCall(request)
        call.enqueue(object : Callback {
            override fun onFailure(call: Call, e: IOException) {
                if (e is LocalIoException) {
                    cb.onError(ApiException(LOCAL_IO_ERROR, e.message ?: "Could not read the selected file"))
                } else {
                    cb.onError(ApiException(0, e.message ?: "Connection failed"))
                }
            }

            override fun onResponse(call: Call, response: Response) {
                response.use { res ->
                    val text = readBody(res)
                    if (!res.isSuccessful) {
                        cb.onError(parseHttpError(res.code, text))
                        return
                    }
                    try {
                        cb.onSuccess(Models.parseUploadResult(JSONObject(text)))
                    } catch (e: Exception) {
                        cb.onError(ApiException(0, "Unexpected response from agent"))
                    }
                }
            }
        })
        return call
    }

    /** Request body that pulls bytes from a ContentResolver stream on demand. */
    private class StreamRequestBody(
        private val open: () -> InputStream,
        private val length: Long,
        private val onProgress: (sent: Long, total: Long) -> Unit
    ) : RequestBody() {
        override fun contentType(): MediaType = OCTET_STREAM

        override fun contentLength(): Long = length

        override fun writeTo(sink: BufferedSink) {
            val input = try {
                open()
            } catch (e: IOException) {
                throw LocalIoException(e.message ?: "Could not read the selected file")
            } catch (e: RuntimeException) {
                throw LocalIoException(e.message ?: "Could not read the selected file")
            }
            input.use {
                val buffer = ByteArray(TRANSFER_BUFFER_BYTES)
                var sent = 0L
                var lastPercent = -1
                var lastReported = 0L
                while (true) {
                    val read = try {
                        input.read(buffer)
                    } catch (e: IOException) {
                        throw LocalIoException(e.message ?: "Could not read the selected file")
                    }
                    if (read < 0) break
                    if (read == 0) continue
                    sink.write(buffer, 0, read)
                    sent += read
                    if (length > 0) {
                        val pct = ((sent * 100) / length).coerceIn(0, 100).toInt()
                        if (pct != lastPercent) {
                            lastPercent = pct
                            onProgress(sent, length)
                        }
                    } else if (sent - lastReported >= PROGRESS_STEP_BYTES) {
                        lastReported = sent
                        onProgress(sent, -1L)
                    }
                }
                onProgress(sent, length)
            }
        }
    }

    private fun <T> get(path: String, cb: ApiCallback<T>, parse: (String) -> T) {
        val request = Request.Builder()
            .url(baseUrl + path)
            .header("X-Auth-Token", token)
            .get()
            .build()
        execute(request, cb, parse)
    }

    private fun <T> post(path: String, json: String, cb: ApiCallback<T>, parse: (String) -> T) {
        val request = Request.Builder()
            .url(baseUrl + path)
            .header("X-Auth-Token", token)
            .post(json.toRequestBody(JSON_MEDIA))
            .build()
        execute(request, cb, parse)
    }

    private fun <T> execute(request: Request, cb: ApiCallback<T>, parse: (String) -> T) {
        httpClient.newCall(request).enqueue(object : Callback {
            override fun onFailure(call: Call, e: IOException) {
                cb.onError(ApiException(0, e.message ?: "Connection failed"))
            }

            override fun onResponse(call: Call, response: Response) {
                response.use { res ->
                    val text = readBody(res)
                    if (!res.isSuccessful) {
                        cb.onError(parseHttpError(res.code, text))
                        return
                    }
                    try {
                        cb.onSuccess(parse(text))
                    } catch (e: Exception) {
                        cb.onError(ApiException(0, "Unexpected response from agent"))
                    }
                }
            }
        })
    }

    companion object {
        private val JSON_MEDIA = "application/json; charset=utf-8".toMediaType()
        private val OCTET_STREAM = "application/octet-stream".toMediaType()

        const val DEFAULT_PORT = 8765

        /** ApiException code for failures writing to the phone's chosen save location. */
        const val LOCAL_IO_ERROR = -2

        /** ApiException code for an image preview over the size limit. */
        const val PREVIEW_TOO_LARGE_ERROR = -3

        private const val TRANSFER_BUFFER_BYTES = 64 * 1024
        private const val PROGRESS_STEP_BYTES = 256L * 1024L

        /**
         * Accepts "192.168.1.8", "192.168.1.8:8765" or a full http(s) URL and
         * returns a clean base URL without a trailing slash. A bare http host
         * (no port) targets the agent's default port, 8765.
         */
        fun normalizeBaseUrl(raw: String): String? {
            var text = raw.trim()
            if (text.isEmpty()) return null
            if (!text.startsWith("http://", true) && !text.startsWith("https://", true)) {
                text = "http://$text"
            }
            val parsed = text.toHttpUrlOrNull() ?: return null
            if (parsed.scheme != "http" && parsed.scheme != "https") return null
            if (parsed.host.isBlank()) return null
            val finalUrl = if (parsed.scheme == "http" && parsed.port == 80) {
                parsed.newBuilder().port(DEFAULT_PORT).build()
            } else {
                parsed
            }
            return finalUrl.toString().trimEnd('/')
        }

        /**
         * http(s) base URL -> ws(s) screen-stream URL with URL-encoded token.
         * [monitor] picks a display index from `/api/monitors`; null streams
         * the primary display.
         */
        fun buildWsUrl(baseUrl: String, token: String, monitor: Int? = null): String = buildString {
            append(baseUrl.trimEnd('/').replaceFirst("http://", "ws://").replaceFirst("https://", "wss://"))
            append("/ws/screen?token=")
            append(URLEncoder.encode(token, "UTF-8"))
            if (monitor != null) {
                append("&monitor=")
                append(monitor)
            }
        }

        val httpClient: OkHttpClient by lazy {
            OkHttpClient.Builder()
                .connectTimeout(4, TimeUnit.SECONDS)
                .readTimeout(10, TimeUnit.SECONDS)
                .writeTimeout(10, TimeUnit.SECONDS)
                .pingInterval(20, TimeUnit.SECONDS)
                .retryOnConnectionFailure(true)
                .build()
        }

        /** Longer timeouts for large file transfers; shares the connection pool. */
        private val transferClient: OkHttpClient by lazy {
            httpClient.newBuilder()
                .connectTimeout(10, TimeUnit.SECONDS)
                .readTimeout(60, TimeUnit.SECONDS)
                .writeTimeout(60, TimeUnit.SECONDS)
                .build()
        }

        fun login(baseUrl: String, pin: String, cb: ApiCallback<LoginResult>) {
            val body = JSONObject().put("pin", pin).toString().toRequestBody(JSON_MEDIA)
            val request = Request.Builder().url("$baseUrl/api/login").post(body).build()
            httpClient.newCall(request).enqueue(object : Callback {
                override fun onFailure(call: Call, e: IOException) {
                    cb.onError(ApiException(0, e.message ?: "Connection failed"))
                }

                override fun onResponse(call: Call, response: Response) {
                    response.use { res ->
                        val text = readBody(res)
                        if (!res.isSuccessful) {
                            cb.onError(parseHttpError(res.code, text))
                            return
                        }
                        try {
                            cb.onSuccess(Models.parseLogin(JSONObject(text)))
                        } catch (e: Exception) {
                            cb.onError(ApiException(0, "Unexpected response from agent"))
                        }
                    }
                }
            })
        }

        private fun readBody(response: Response): String = try {
            response.body?.string().orEmpty()
        } catch (e: IOException) {
            ""
        }

        private fun parseHttpError(code: Int, body: String): ApiException {
            val detail = try {
                JSONObject(body).optString("detail")
            } catch (e: Exception) {
                ""
            }
            return ApiException(code, detail.ifBlank { "HTTP $code" })
        }
    }
}
