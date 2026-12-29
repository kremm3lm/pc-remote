package com.pcremote.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class QrConnectTest {
    @Test
    fun parsesUrlAndPinFromAgentPayload() {
        val parsed = QrConnectPayload.parse(
            "pcremote://connect?url=http%3A%2F%2F192.168.1.10%3A8765&pin=482913"
        )
        assertEquals("http://192.168.1.10:8765", parsed?.url)
        assertEquals("482913", parsed?.pin)
    }

    @Test
    fun parsesUrlWithoutPin() {
        val parsed = QrConnectPayload.parse(
            "pcremote://connect?url=http%3A%2F%2F192.168.1.10%3A8765"
        )
        assertEquals("http://192.168.1.10:8765", parsed?.url)
        assertNull(parsed?.pin)
    }

    @Test
    fun acceptsParameterOrderAndTrailingSlash() {
        val parsed = QrConnectPayload.parse(
            "pcremote://connect/?pin=123456&url=http%3A%2F%2F10.0.0.5%3A8765"
        )
        assertEquals("http://10.0.0.5:8765", parsed?.url)
        assertEquals("123456", parsed?.pin)
    }

    @Test
    fun rejectsOtherQrCodesAndMalformedPayloads() {
        assertNull(QrConnectPayload.parse("https://example.com"))
        assertNull(QrConnectPayload.parse("pcremote://connect?pin=123456"))
        assertNull(QrConnectPayload.parse("pcremote://connect?url="))
        assertNull(QrConnectPayload.parse("pcremote://connect?url=%zz"))
        assertNull(QrConnectPayload.parse(""))
    }
}
