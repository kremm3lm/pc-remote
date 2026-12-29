package com.pcremote.app

import android.content.Context
import android.content.res.Resources
import android.util.TypedValue

/**
 * Resolved palette/dimension values for the theme currently installed on a
 * context. The frame/bar/art drawables read their colors and metrics from here
 * so every screen follows values/themes.xml without hard-coding palettes.
 *
 * One instance is cached per theme id: the activity is recreated whenever the
 * user picks another theme, so a single-entry cache is enough.
 */
internal class ThemeTokens private constructor(
    val id: String,
    private val colors: Map<String, Int>,
    private val dims: Map<String, Float>,
    val density: Float,
) {
    fun c(name: String): Int = colors[name] ?: 0xFFFF00FF.toInt()
    fun d(name: String): Float = dims[name] ?: 0f
    fun px(dp: Float): Float = dp * density

    val light: Boolean get() = id == "win95"

    companion object {
        private val COLOR_NAMES = listOf(
            "bg", "bg_deep", "surface", "surface_variant", "header_bg", "nav_bg",
            "subbox_bg", "input_bg", "stroke", "primary", "primary_dim", "primary_stroke",
            "on_accent", "cyan", "cyan_dim", "cyan_stroke", "emerald", "emerald_bright",
            "emerald_dim", "emerald_stroke", "warning", "warning_dim", "warning_stroke",
            "danger", "danger_solid", "danger_dim", "danger_stroke",
            "text_primary", "text_secondary", "text_muted", "icon_ink", "white",
            "scrim", "scrim_heavy", "ripple", "ripple_accent", "bar_bg",
            "bar_cyan_start", "bar_cyan_end", "bar_emerald_start", "bar_emerald_end",
            "bar_amber_start", "bar_amber_end", "bar_rose_start", "bar_rose_end",
        )
        private val DIM_NAMES = listOf(
            "radius_card", "radius_card_soft", "radius_button", "radius_button_sm",
            "radius_input", "radius_chip", "radius_dialog", "radius_sheet", "radius_key",
            "radius_logo", "radius_circle", "radius_progress", "radius_screen",
            "radius_terminal", "radius_nav_indicator",
            "stroke_card", "stroke_input", "stroke_focus", "stroke_chip", "stroke_button",
        )

        @Volatile
        private var cached: ThemeTokens? = null

        fun get(context: Context, theme: Resources.Theme? = null): ThemeTokens {
            val t = theme ?: context.theme
            val density = context.resources.displayMetrics.density
            val id = currentThemeId(context, t)
            cached?.let { if (it.id == id && it.density == density) return it }
            synchronized(this) {
                cached?.let { if (it.id == id && it.density == density) return it }
                val tokens = load(context, t, id, density)
                cached = tokens
                return tokens
            }
        }

        private fun currentThemeId(context: Context, theme: Resources.Theme): String {
            val res = context.resources
            val idAttr = res.getIdentifier("theme_id", "attr", context.packageName)
            if (idAttr == 0) return Themes.DEFAULT_ID
            val ta = theme.obtainStyledAttributes(intArrayOf(idAttr))
            return try {
                Themes.normalize(ta.getString(0))
            } finally {
                ta.recycle()
            }
        }

        private fun load(
            context: Context,
            theme: Resources.Theme,
            id: String,
            density: Float,
        ): ThemeTokens {
            val res = context.resources
            val pkg = context.packageName
            val tv = TypedValue()
            val colors = HashMap<String, Int>(COLOR_NAMES.size * 2)
            for (name in COLOR_NAMES) {
                val attr = res.getIdentifier(name, "attr", pkg)
                val ok = attr != 0 && theme.resolveAttribute(attr, tv, true)
                colors[name] = when {
                    !ok -> 0xFFFF00FF.toInt()
                    tv.resourceId != 0 -> context.getColor(tv.resourceId)
                    else -> tv.data
                }
            }
            val dims = HashMap<String, Float>(DIM_NAMES.size * 2)
            for (name in DIM_NAMES) {
                val attr = res.getIdentifier(name, "attr", pkg)
                val ok = attr != 0 && theme.resolveAttribute(attr, tv, true)
                dims[name] = when {
                    !ok -> 0f
                    tv.type == TypedValue.TYPE_DIMENSION -> TypedValue.complexToFloat(tv.data)
                    else -> tv.data.toFloat()
                }
            }
            return ThemeTokens(id, colors, dims, density)
        }
    }
}

internal fun withAlpha(color: Int, alpha: Float): Int {
    val a = (alpha.coerceIn(0f, 1f) * 255f + 0.5f).toInt()
    return (color and 0x00FFFFFF) or (a shl 24)
}

internal fun mixColors(a: Int, b: Int, t: Float): Int {
    val k = t.coerceIn(0f, 1f)
    val aa = ((a ushr 24) and 0xFF)
    val ba = ((b ushr 24) and 0xFF)
    val r = (((a ushr 16) and 0xFF) * (1 - k) + ((b ushr 16) and 0xFF) * k).toInt()
    val g = (((a ushr 8) and 0xFF) * (1 - k) + ((b ushr 8) and 0xFF) * k).toInt()
    val bl = ((a and 0xFF) * (1 - k) + (b and 0xFF) * k).toInt()
    val al = (aa * (1 - k) + ba * k).toInt()
    return (al shl 24) or (r shl 16) or (g shl 8) or bl
}
