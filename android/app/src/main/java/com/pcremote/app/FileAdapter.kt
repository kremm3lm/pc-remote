package com.pcremote.app

import android.content.Context
import android.content.res.ColorStateList
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.ImageView
import android.widget.TextView

/** Rows of the PC folder listing used by the Wi-Fi files screen. */
class FileAdapter(
    private val onClick: (FileEntry) -> Unit,
    private val onDownload: (FileEntry) -> Unit,
    private val onDelete: (FileEntry) -> Unit,
    private val onRename: (FileEntry) -> Unit
) : BaseAdapter() {

    private var items: List<FileEntry> = emptyList()
    private var transferBusy = false

    fun submit(newItems: List<FileEntry>) {
        items = newItems
        notifyDataSetChanged()
    }

    /** While a transfer runs, download actions are disabled. */
    fun setTransferBusy(busy: Boolean) {
        if (transferBusy == busy) return
        transferBusy = busy
        notifyDataSetChanged()
    }

    override fun getCount(): Int = items.size
    override fun getItem(position: Int): FileEntry = items[position]
    override fun getItemId(position: Int): Long = items[position].path.hashCode().toLong()

    override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
        val view = convertView ?: LayoutInflater.from(parent.context)
            .inflate(R.layout.item_file, parent, false)
        val holder = view.tag as? Holder ?: Holder(view).also { view.tag = it }
        val item = items[position]
        val context: Context = parent.context

        holder.icon.setImageResource(if (item.isDir) R.drawable.ic_folder else R.drawable.ic_file)
        val iconColor = Themes.color(context, if (item.isDir) R.attr.primary else R.attr.text_secondary)
        holder.icon.imageTintList = ColorStateList.valueOf(iconColor)
        holder.name.text = item.name

        val modified = Sync.formatModified(item.modified)
        holder.meta.text = when {
            item.isDir && modified.isNotEmpty() -> context.getString(R.string.files_meta_folder, modified)
            item.isDir -> context.getString(R.string.files_kind_folder)
            modified.isNotEmpty() -> context.getString(R.string.files_meta_file, Fmt.bytes(item.size), modified)
            else -> Fmt.bytes(item.size)
        }

        holder.row.setOnClickListener { onClick(item) }
        if (item.isDir) {
            holder.download.visibility = View.GONE
            holder.download.setOnClickListener(null)
        } else {
            holder.download.visibility = View.VISIBLE
            holder.download.isEnabled = !transferBusy
            holder.download.alpha = if (transferBusy) 0.35f else 1f
            holder.download.contentDescription = context.getString(R.string.files_download_desc, item.name)
            holder.download.setOnClickListener { if (!transferBusy) onDownload(item) }
        }
        holder.rename.contentDescription = context.getString(R.string.files_rename_desc, item.name)
        holder.rename.setOnClickListener { onRename(item) }
        holder.delete.contentDescription = context.getString(R.string.files_delete_desc, item.name)
        holder.delete.setOnClickListener { onDelete(item) }
        return view
    }

    private class Holder(view: View) {
        val row: View = view.findViewById(R.id.fileRow)
        val icon: ImageView = view.findViewById(R.id.fileIcon)
        val name: TextView = view.findViewById(R.id.fileName)
        val meta: TextView = view.findViewById(R.id.fileMeta)
        val rename: ImageView = view.findViewById(R.id.fileRename)
        val download: ImageView = view.findViewById(R.id.fileDownload)
        val delete: ImageView = view.findViewById(R.id.fileDelete)
    }
}
