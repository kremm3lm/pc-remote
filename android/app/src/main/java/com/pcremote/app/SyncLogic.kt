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

    // ------------------------------------------------------------ files view

    /** Largest image the app downloads into its cache for an inline preview. */
    const val MAX_PREVIEW_BYTES = 20L * 1024L * 1024L

    const val SORT_NAME = "name"
    const val SORT_SIZE = "size"
    const val SORT_DATE = "date"

    private val IMAGE_EXTENSIONS = setOf("jpg", "jpeg", "png", "webp", "gif", "bmp")

    /** True for image files the Android BitmapFactory decoder can usually show. */
    fun isImageFile(name: String): Boolean {
        val dot = name.lastIndexOf('.')
        if (dot <= 0 || dot == name.length - 1) return false
        return name.substring(dot + 1).lowercase() in IMAGE_EXTENSIONS
    }

    /**
     * Keeps entries whose name contains [query] (case-insensitive). A blank
     * query returns the list unchanged.
     */
    fun filterEntries(entries: List<FileEntry>, query: String): List<FileEntry> {
        val needle = query.trim()
        if (needle.isEmpty()) return entries
        return entries.filter { it.name.contains(needle, ignoreCase = true) }
    }

    /**
     * Folders first, then files, mirroring the agent's listing. Folders are
     * always sorted by name; files follow [sort] — name (A→Z), size (largest
     * first) or date (newest first). Ties fall back to the name.
     */
    fun sortEntries(entries: List<FileEntry>, sort: String): List<FileEntry> {
        val byName = compareBy<FileEntry> { it.name.lowercase() }.thenBy { it.name }
        return entries.sortedWith { left, right ->
            if (left.isDir != right.isDir) return@sortedWith if (left.isDir) -1 else 1
            if (left.isDir || sort == SORT_NAME) return@sortedWith byName.compare(left, right)
            val primary = when (sort) {
                SORT_SIZE -> right.size.compareTo(left.size)
                SORT_DATE -> right.modified.compareTo(left.modified)
                else -> 0
            }
            if (primary != 0) primary else byName.compare(left, right)
        }
    }

    /** Applies the folder search box and sort chip to the loaded entries. */
    fun arrangeEntries(entries: List<FileEntry>, query: String, sort: String): List<FileEntry> =
        sortEntries(filterEntries(entries, query), sort)
}
