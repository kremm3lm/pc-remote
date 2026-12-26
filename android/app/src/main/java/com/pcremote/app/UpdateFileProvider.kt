package com.pcremote.app

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import java.io.File
import java.io.FileNotFoundException

/**
 * Read-only content provider that exposes the verified update APK from the
 * app's private cache to the system package installer.
 *
 * Android 7+ forbids `file://` URIs between apps, and the app deliberately has
 * no AndroidX dependency, so this small framework-only provider replaces
 * FileProvider. Only `PC-Remote-<versionCode>.apk` files inside the update
 * cache folder can be opened, and the provider is not exported: access is
 * granted per-URI by the installer intent.
 */
class UpdateFileProvider : ContentProvider() {

    override fun onCreate(): Boolean = true

    override fun getType(uri: Uri): String? =
        if (resolveFile(uri) != null) APK_MIME else null

    override fun query(
        uri: Uri,
        projection: Array<out String>?,
        selection: String?,
        selectionArgs: Array<out String>?,
        sortOrder: String?,
    ): Cursor? {
        val file = resolveFile(uri) ?: return null
        val columns: Array<String> = if (projection.isNullOrEmpty()) {
            arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
        } else {
            projection.map { it }.toTypedArray()
        }
        val cursor = MatrixCursor(columns, 1)
        cursor.addRow(columns.map { column ->
            when (column) {
                OpenableColumns.DISPLAY_NAME -> file.name
                OpenableColumns.SIZE -> file.length()
                else -> null
            }
        })
        return cursor
    }

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") throw SecurityException("Update files are read-only")
        val file = resolveFile(uri) ?: throw FileNotFoundException("Update file not found")
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun insert(uri: Uri, values: ContentValues?): Uri? =
        throw UnsupportedOperationException("Read-only provider")

    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?): Int =
        throw UnsupportedOperationException("Read-only provider")

    override fun update(
        uri: Uri,
        values: ContentValues?,
        selection: String?,
        selectionArgs: Array<out String>?,
    ): Int = throw UnsupportedOperationException("Read-only provider")

    private fun resolveFile(uri: Uri): File? {
        if (uri.authority != AUTHORITY) return null
        val name = uri.lastPathSegment ?: return null
        if (!APK_NAME.matches(name)) return null
        val ctx = context ?: return null
        return try {
            val dir = File(ctx.cacheDir, AppUpdater.UPDATES_DIR).canonicalFile
            val file = File(dir, name).canonicalFile
            if (file.parentFile != dir || !file.isFile) null else file
        } catch (e: Exception) {
            null
        }
    }

    companion object {
        const val AUTHORITY = "com.pcremote.app.updates"
        const val APK_MIME = "application/vnd.android.package-archive"

        private val APK_NAME = Regex("PC-Remote-[0-9]+\\.apk")
    }
}
