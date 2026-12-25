package com.pcremote.app

import okhttp3.Call
import okhttp3.Callback
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import org.json.JSONObject
import java.io.IOException
import java.net.URLEncoder
import java.util.concurrent.TimeUnit

class ApiException(val code: Int, message: String) : Exception(message) {
    val isUnauthorized: Boolean get() = code == 401
}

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

        const val DEFAULT_PORT = 8765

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

        /** http(s) base URL -> ws(s) screen-stream URL with URL-encoded token. */
        fun buildWsUrl(baseUrl: String, token: String): String = buildString {
            append(baseUrl.trimEnd('/').replaceFirst("http://", "ws://").replaceFirst("https://", "wss://"))
            append("/ws/screen?token=")
            append(URLEncoder.encode(token, "UTF-8"))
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
