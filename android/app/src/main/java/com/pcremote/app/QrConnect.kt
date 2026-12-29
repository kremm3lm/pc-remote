package com.pcremote.app

import java.net.URLDecoder

/** Local connection details encoded in the Windows agent's QR code. */
data class QrConnect(val url: String, val pin: String?)

/**
 * Parser for the `pcremote://connect?url=...&pin=...` payload shown by the
 * Windows agent. Pure Kotlin so it can be unit-tested on the JVM.
 */
object QrConnectPayload {
    private const val PREFIX = "pcremote://connect"
    private const val MAX_LENGTH = 2048

    fun parse(raw: String): QrConnect? {
        val text = raw.trim()
        if (text.isEmpty() || text.length > MAX_LENGTH) return null
        if (!text.startsWith(PREFIX, ignoreCase = true)) return null
        val after = text.substring(PREFIX.length)
        val query = when {
            after.startsWith("?") -> after.substring(1)
            after.startsWith("/?") -> after.substring(2)
            else -> return null
        }
        val params = HashMap<String, String>()
        for (part in query.split('&')) {
            if (part.isEmpty()) continue
            val eq = part.indexOf('=')
            if (eq <= 0) continue
            val key = decode(part.substring(0, eq)) ?: return null
            val value = decode(part.substring(eq + 1)) ?: return null
            if (!params.containsKey(key)) params[key] = value
        }
        val url = params["url"]?.trim().orEmpty()
        if (url.isEmpty()) return null
        val pin = params["pin"]?.trim()?.takeIf { it.isNotEmpty() }
        return QrConnect(url, pin)
    }

    private fun decode(value: String): String? = try {
        URLDecoder.decode(value, "UTF-8")
    } catch (_: Exception) {
        null
    }
}
