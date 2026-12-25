package com.pcremote.app

import android.content.Context
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.ImageView
import android.widget.TextView

class ProcessAdapter(private val onKill: (ProcessInfo) -> Unit) : BaseAdapter() {

    private var items: List<ProcessInfo> = emptyList()

    fun submit(newItems: List<ProcessInfo>) {
        items = newItems
        notifyDataSetChanged()
    }

    override fun getCount(): Int = items.size
    override fun getItem(position: Int): ProcessInfo = items[position]
    override fun getItemId(position: Int): Long = items[position].pid.toLong()

    override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
        val view = convertView ?: LayoutInflater.from(parent.context)
            .inflate(R.layout.item_process, parent, false)
        val holder = view.tag as? Holder ?: Holder(view).also { view.tag = it }
        val item = items[position]
        val context: Context = parent.context

        holder.name.text = item.name
        val user = item.username?.substringAfterLast('\\')?.takeIf { it.isNotBlank() } ?: "—"
        holder.meta.text = context.getString(
            R.string.proc_meta,
            item.pid,
            user,
            Fmt.percent(item.cpuPercent, 1),
            Fmt.bytes(item.memoryBytes)
        )

        if (item.protected) {
            holder.badge.visibility = View.VISIBLE
            holder.kill.visibility = View.GONE
            holder.kill.setOnClickListener(null)
            holder.killLock.visibility = View.VISIBLE
            holder.killLock.contentDescription = context.getString(R.string.proc_protected)
            holder.killLock.isEnabled = false
        } else {
            holder.badge.visibility = View.GONE
            holder.killLock.visibility = View.GONE
            holder.kill.visibility = View.VISIBLE
            holder.kill.isEnabled = true
            holder.kill.contentDescription = context.getString(R.string.proc_kill_desc, item.name)
            holder.kill.setOnClickListener { onKill(item) }
        }
        return view
    }

    private class Holder(view: View) {
        val name: TextView = view.findViewById(R.id.procName)
        val meta: TextView = view.findViewById(R.id.procMeta)
        val kill: TextView = view.findViewById(R.id.procKill)
        val killLock: ImageView = view.findViewById(R.id.procKillLock)
        val badge: View = view.findViewById(R.id.procProtectedBadge)
    }
}
