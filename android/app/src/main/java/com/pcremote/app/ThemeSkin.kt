package com.pcremote.app

import android.content.Context
import java.util.Locale

/**
 * Per-theme runtime text/colour transforms for shared chrome (bottom navigation
 * and the connection status pill) plus a couple of helpers used by dashboards.
 * Static per-theme labels live in the generated dashboard layouts.
 */
internal object ThemeSkin {

    private val BRACKET_THEMES = setOf("matrix", "dos", "cockpit", "cyber")
    private val UPPER_THEMES = setOf("matrix", "dos", "tactical", "cockpit", "cyber", "pixel")

    private fun idOf(context: Context): String = ThemeTokens.get(context).id

    /** Bottom navigation label: `[HOME]` on bracket themes, uppercase on HUD themes. */
    fun navLabel(context: Context, base: String): String {
        val id = idOf(context)
        var text = base
        if (id in UPPER_THEMES) text = text.uppercase(Locale.ROOT)
        if (id in BRACKET_THEMES) text = "[$text]"
        return text
    }

    /** Colour for a selected/unselected bottom nav item on the active theme. */
    fun navColor(context: Context, selected: Boolean): Int {
        val tk = ThemeTokens.get(context)
        return when {
            selected && tk.id == "cyber" -> tk.c("on_accent") // yellow filled tab needs dark ink
            selected -> tk.c("primary")
            tk.id == "win95" -> tk.c("text_primary")
            else -> tk.c("text_secondary")
        }
    }

    /** Connection status pill text for the active theme (labels are kept verbatim). */
    fun status(context: Context, online: Boolean, customLabel: String?, defaultText: String): String {
        if (customLabel != null) return customLabel
        if (Lang.isArabic(context)) return defaultText
        return when (idOf(context)) {
            "matrix" -> if (online) "[ONLINE: ACTIVE]" else "[OFFLINE]"
            "dos" -> if (online) "[ONLINE]" else "[OFFLINE]"
            "cyber" -> if (online) "NET_LINK: ONLINE" else "NET_LINK: OFFLINE"
            "cockpit" -> if (online) "TELEMETRY CONNECTED" else "TELEMETRY LOST"
            "pixel" -> if (online) "Online //" else "Offline //"
            "tactical" -> if (online) "ONLINE • LOCAL_NET" else "OFFLINE • NO_LINK"
            "synthwave" -> if (online) "ONLINE ✦" else "OFFLINE ✦"
            "win95" -> if (online) "Connected" else "Disconnected"
            else -> defaultText
        }
    }

    /** Theme-specific power card label styling helper (used by generated dashboards). */
    fun powerTitle(layoutId: String): String = layoutId
}
