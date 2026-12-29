package com.pcremote.app

import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeWriter
import org.junit.Assert.assertEquals
import org.junit.Test

/** Verifies the same ZXing setup the scanner uses can read the agent's QR payload. */
class QrScanDecodeTest {
    private val hints: Map<DecodeHintType, Any> = mapOf(
        DecodeHintType.TRY_HARDER to true,
        DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE)
    )

    private fun decode(luma: ByteArray, width: Int, height: Int): String? {
        val reader = MultiFormatReader()
        reader.setHints(hints)
        return try {
            val source = PlanarYUVLuminanceSource(luma, width, height, 0, 0, width, height, false)
            reader.decodeWithState(BinaryBitmap(HybridBinarizer(source))).text
        } catch (_: Exception) {
            null
        } finally {
            reader.reset()
        }
    }

    /** Renders [payload] like the on-screen QR dialog: black on white, quiet zone, ~8 px modules. */
    private fun renderQr(payload: String, scale: Int = 8): Triple<ByteArray, Int, Int> {
        val matrix = QRCodeWriter().encode(payload, BarcodeFormat.QR_CODE, 0, 0)
        val quiet = 4
        val width = (matrix.width + quiet * 2) * scale
        val height = (matrix.height + quiet * 2) * scale
        val luma = ByteArray(width * height) { -1 } // 0xFF = white
        for (my in 0 until matrix.height) {
            for (mx in 0 until matrix.width) {
                if (!matrix.get(mx, my)) continue
                val ox = (mx + quiet) * scale
                val oy = (my + quiet) * scale
                for (dy in 0 until scale) {
                    val row = (oy + dy) * width + ox
                    for (dx in 0 until scale) luma[row + dx] = 0
                }
            }
        }
        return Triple(luma, width, height)
    }

    @Test
    fun zxingDecodesAgentPayloadFromLumaFrame() {
        val payload = "pcremote://connect?url=http%3A%2F%2F192.168.1.10%3A8765&pin=482913"
        val (luma, width, height) = renderQr(payload)
        val decoded = decode(luma, width, height)
        assertEquals(payload, decoded)
        val parsed = QrConnectPayload.parse(requireNotNull(decoded))
        assertEquals("http://192.168.1.10:8765", parsed?.url)
        assertEquals("482913", parsed?.pin)
    }

    @Test
    fun zxingDecodesQrRotatedSidewaysInSensorFrame() {
        // In portrait the camera's Y plane is landscape: a PC screen in front of
        // the phone appears rotated by 90 degrees inside the raw sensor frame.
        val payload = "pcremote://connect?url=http%3A%2F%2F192.168.1.10%3A8765&pin=482913"
        val (src, w, h) = renderQr(payload, scale = 4)
        for (quarterTurns in intArrayOf(1, 3)) {
            val rotatedW = if (quarterTurns == 1) h else h
            val rotatedH = if (quarterTurns == 1) w else w
            val rotated = ByteArray(rotatedW * rotatedH)
            for (y in 0 until h) {
                for (x in 0 until w) {
                    val v = src[y * w + x]
                    if (quarterTurns == 1) {
                        // 90 degrees clockwise: (x, y) -> (h - 1 - y, x)
                        rotated[x * rotatedW + (h - 1 - y)] = v
                    } else {
                        // 90 degrees counter-clockwise: (x, y) -> (y, w - 1 - x)
                        rotated[(w - 1 - x) * rotatedW + y] = v
                    }
                }
            }
            assertEquals(payload, decode(rotated, rotatedW, rotatedH))
        }
    }
}
