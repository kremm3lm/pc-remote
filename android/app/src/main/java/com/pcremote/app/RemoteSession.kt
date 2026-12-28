package com.pcremote.app

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Handler
import android.os.Looper
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import org.json.JSONObject

/**
 * One authenticated screen-streaming WebSocket. Incoming JPEG frames are
 * decoded into RGB_565 bitmaps and recycled through a tiny two-buffer pool.
 */
class RemoteSession(
    baseUrl: String,
    token: String,
    private val client: OkHttpClient,
    private val listener: Listener,
    monitor: Int? = null
) : WebSocketListener() {

    interface Listener {
        fun onScreenOpen(session: RemoteSession)
        fun onScreenFrame(session: RemoteSession, bitmap: Bitmap)
        fun onScreenClosed(session: RemoteSession, code: Int, reason: String?)
    }

    private val main = Handler(Looper.getMainLooper())
    private val bufferLock = Any()
    private var spare: Bitmap? = null

    @Volatile
    private var closed = false

    @Volatile
    private var open = false

    private var notified = false
    private var webSocket: WebSocket? = null

    private val wsUrl: String = ApiClient.buildWsUrl(baseUrl, token, monitor)

    fun connect() {
        val request = Request.Builder().url(wsUrl).build()
        webSocket = client.newWebSocket(request, this)
    }

    fun isOpen(): Boolean = open && !closed

    fun send(command: JSONObject) {
        if (!closed) webSocket?.send(command.toString())
    }

    fun close() {
        if (closed) return
        closed = true
        open = false
        webSocket?.cancel()
        synchronized(bufferLock) {
            spare?.recycle()
            spare = null
        }
    }

    fun release(bitmap: Bitmap?) {
        if (bitmap == null) return
        var recycle = false
        synchronized(bufferLock) {
            if (closed || spare != null || bitmap.isRecycled || !bitmap.isMutable) {
                recycle = true
            } else {
                spare = bitmap
            }
        }
        if (recycle && !bitmap.isRecycled) bitmap.recycle()
    }

    private fun takeSpare(): Bitmap? = synchronized(bufferLock) {
        val b = spare
        spare = null
        b
    }

    private fun decodeFrame(data: ByteArray): Bitmap? {
        val reuse = takeSpare()
        val first = BitmapFactory.Options().apply {
            inPreferredConfig = Bitmap.Config.RGB_565
            if (reuse != null && !reuse.isRecycled) {
                inMutable = true
                inBitmap = reuse
            }
        }
        return try {
            val decoded = BitmapFactory.decodeByteArray(data, 0, data.size, first)
            if (decoded == null && reuse != null && !reuse.isRecycled) reuse.recycle()
            decoded
        } catch (e: Exception) {
            // Incompatible/recycled inBitmap: recycle it and retry fresh.
            if (reuse != null && !reuse.isRecycled) reuse.recycle()
            try {
                val fresh = BitmapFactory.Options().apply { inPreferredConfig = Bitmap.Config.RGB_565 }
                BitmapFactory.decodeByteArray(data, 0, data.size, fresh)
            } catch (e2: Exception) {
                null
            }
        }
    }

    override fun onOpen(webSocket: WebSocket, response: Response) {
        open = true
        if (closed) {
            webSocket.close(1000, null)
            return
        }
        main.post { if (!closed) listener.onScreenOpen(this) }
    }

    override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
        if (closed) return
        val frame = decodeFrame(bytes.toByteArray()) ?: return
        main.post {
            if (closed) {
                release(frame)
            } else {
                listener.onScreenFrame(this, frame)
            }
        }
    }

    override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
        open = false
        webSocket.close(1000, null)
    }

    override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
        open = false
        notifyClosed(code, reason)
    }

    override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
        open = false
        notifyClosed(response?.code ?: -1, t.message)
    }

    private fun notifyClosed(code: Int, reason: String?) {
        if (closed || notified) return
        notified = true
        main.post {
            if (!closed) listener.onScreenClosed(this, code, reason)
        }
    }
}
