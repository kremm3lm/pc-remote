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
    @Test
    fun zxingDecodesAgentPayloadFromLumaFrame() {
        val payload = "pcremote://connect?url=http%3A%2F%2F192.168.1.10%3A8765&pin=482913"
        val matrix = QRCodeWriter().encode(payload, BarcodeFormat.QR_CODE, 0, 0)
        val quiet = 4
        val scale = 8 // like the on-screen QR dialog a few hundred pixels wide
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
        val reader = MultiFormatReader()
        reader.setHints(
            mapOf(
                DecodeHintType.TRY_HARDER to true,
                DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE)
            )
        )
        val source = PlanarYUVLuminanceSource(luma, width, height, 0, 0, width, height, false)
        val decoded = reader.decodeWithState(BinaryBitmap(HybridBinarizer(source))).text
        reader.reset()
        assertEquals(payload, decoded)
        val parsed = QrConnectPayload.parse(decoded)
        assertEquals("http://192.168.1.10:8765", parsed?.url)
        assertEquals("482913", parsed?.pin)
    }
}
