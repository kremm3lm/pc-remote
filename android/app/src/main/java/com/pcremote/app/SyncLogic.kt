package com.pcremote.app

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/**
 * Pure helpers for Clipboard Sync and the Wi-Fi file browser. Kept free of
 * Android framework types so they can be unit-tested on the JVM.
 */
object Sync {
    /** Agent limit for one clipboard payload, in UTF-8 bytes. */
    const val MAX_CLIPBOARD_BYTES = 1024 * 1024

    /** Agent limit for the remote "text" input action, in characters. */
    const val MAX_QUICK_PASTE_CHARS = 2000

    /** Longest clipboard excerpt shown in a preview box. */
    const val PREVIEW_MAX_CHARS = 1200

    private val MODIFIED_FORMAT: DateTimeFormatter =
        DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm").withZone(ZoneId.systemDefault())

    fun utf8Length(text: String): Int = text.toByteArray(Charsets.UTF_8).size

    /** Number of Unicode code points, matching the agent's `chars().count()`. */
    fun charCount(text: String): Int = text.codePointCount(0, text.length)

    /** First [maxChars] characters of [text]; never splits a surrogate pair. */
    fun limitChars(text: String, maxChars: Int): String {
        if (maxChars <= 0) return ""
        if (text.codePointCount(0, text.length) <= maxChars) return text
        return text.substring(0, text.offsetByCodePoints(0, maxChars))
    }

    /** Single-box excerpt of clipboard text, ending in an ellipsis when cut. */
    fun preview(text: String, maxChars: Int = PREVIEW_MAX_CHARS): String {
        val limited = limitChars(text, maxChars)
        return if (limited.length == text.length) limited else "$limited…"
    }

    fun isTruncatedPreview(text: String, maxChars: Int = PREVIEW_MAX_CHARS): Boolean =
        charCount(text) > maxChars

    /** Finds the entry that collides with [name] (Windows names ignore case). */
    fun findConflict(entries: List<FileEntry>, name: String): FileEntry? =
        entries.firstOrNull { it.name.equals(name, ignoreCase = true) }

    /** Transfer progress 0..100, or -1 when the total size is unknown. */
    fun transferPercent(sent: Long, total: Long): Int {
        if (total <= 0L) return -1
        return ((sent.coerceAtLeast(0L) * 100L) / total).coerceIn(0L, 100L).toInt()
    }

    /** Local modification time for a Unix-seconds timestamp, or "" when unknown. */
    fun formatModified(epochSeconds: Long): String {
        if (epochSeconds <= 0L) return ""
        return MODIFIED_FORMAT.format(Instant.ofEpochSecond(epochSeconds))
    }
}
