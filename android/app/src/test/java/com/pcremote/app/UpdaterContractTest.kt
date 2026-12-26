package com.pcremote.app

import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** JVM tests for the in-app updater's manifest parsing and URL rules. */
class UpdaterContractTest {

    private val manifestUrl = "https://pc-remote-relay.pc-remote-relay.workers.dev/updates/android/latest.json"
        .toHttpUrlOrNull()!!

    @Test
    fun parsesManifestAndResolvesTheApkAgainstTheManifestUrl() {
        val sha = "AB".repeat(32)
        val json = JSONObject()
            .put("version", " v1.3.0 ")
            .put("version_code", 6)
            .put("url", "/updates/android/PC-Remote.apk")
            .put("sha256", sha)
            .put("size", 470_066)
            .put("notes", "Self update")
            .toString()
        val release = AppUpdater.parseRelease(json, manifestUrl)
        assertEquals("1.3.0", release.version)
        assertEquals(6, release.versionCode)
        assertEquals(470_066L, release.size)
        assertEquals("Self update", release.notes)
        assertEquals(sha.lowercase(), release.sha256)
        assertEquals(
            "https://pc-remote-relay.pc-remote-relay.workers.dev/updates/android/PC-Remote.apk",
            release.downloadUrl.toString()
        )
    }

    @Test
    fun acceptsRelativeAndLoopbackLinksButRejectsInsecureHosts() {
        val base = JSONObject()
            .put("version", "1.4.0")
            .put("version_code", 7)
            .put("sha256", "0".repeat(64))
            .put("url", "PC-Remote-7.apk")
        val relative = AppUpdater.parseRelease(base.toString(), manifestUrl)
        assertEquals(
            "https://pc-remote-relay.pc-remote-relay.workers.dev/updates/android/PC-Remote-7.apk",
            relative.downloadUrl.toString()
        )

        val loopback = JSONObject(base.toString()).put("url", "http://127.0.0.1:8787/updates/android/PC-Remote.apk")
        assertEquals("http", AppUpdater.parseRelease(loopback.toString(), manifestUrl).downloadUrl.scheme)

        val plainHttp = JSONObject(base.toString()).put("url", "http://relay.example/PC-Remote.apk")
        assertRejected(plainHttp.toString(), "HTTPS")

        val credentials = JSONObject(base.toString()).put("url", "https://user:pass@relay.example/PC-Remote.apk")
        assertRejected(credentials.toString(), "HTTPS")

        val otherScheme = JSONObject(base.toString()).put("url", "ftp://relay.example/PC-Remote.apk")
        assertRejected(otherScheme.toString(), "download URL")
    }

    @Test
    fun rejectsMalformedOrDangerousManifests() {
        val valid = JSONObject()
            .put("version", "1.3.0")
            .put("version_code", 6)
            .put("sha256", "a".repeat(64))
            .put("url", "/updates/android/PC-Remote.apk")
            .put("size", 100)

        assertRejected(JSONObject(valid.toString()).put("version_code", 0).toString(), "version code")
        assertRejected(JSONObject(valid.toString()).put("version_code", -3).toString(), "version code")
        assertRejected(JSONObject(valid.toString()).put("sha256", "abc").toString(), "sha256")
        assertRejected(JSONObject(valid.toString()).put("sha256", "z".repeat(64)).toString(), "sha256")
        assertRejected(JSONObject(valid.toString()).put("size", -1).toString(), "large")
        assertRejected(
            JSONObject(valid.toString()).put("size", AppUpdater.MAX_APK_BYTES + 1).toString(),
            "large"
        )
        assertRejected(JSONObject(valid.toString()).put("url", " ").toString(), "no download URL")
        assertRejected("{not json", "manifest")
    }

    @Test
    fun versionAndFileNamingFollowTheManifestCode() {
        assertEquals("PC-Remote-6.apk", AppUpdater.apkName(6))
        assertEquals(
            "https://pc-remote-relay.pc-remote-relay.workers.dev/updates/android/latest.json",
            AppUpdater.latestUrl.toString()
        )
        assertTrue(AppUpdater.isAllowedUpdateUrl("https://relay.example/updates/android/PC-Remote.apk".toHttpUrlOrNull()!!))
        assertTrue(AppUpdater.isAllowedUpdateUrl("http://localhost:8787/PC-Remote.apk".toHttpUrlOrNull()!!))
        assertFalse(AppUpdater.isAllowedUpdateUrl("http://192.168.1.9:8787/PC-Remote.apk".toHttpUrlOrNull()!!))
    }

    private fun assertRejected(json: String, expectedFragment: String) {
        try {
            AppUpdater.parseRelease(json, manifestUrl)
            fail("expected the manifest to be rejected: $json")
        } catch (e: IllegalArgumentException) {
            assertTrue(
                "expected '${e.message}' to mention '$expectedFragment'",
                e.message.orEmpty().contains(expectedFragment, ignoreCase = true)
            )
        } catch (e: Exception) {
            // JSON errors from org.json are fine for malformed input.
            assertTrue(e.message.orEmpty().isNotEmpty())
        }
    }
}
