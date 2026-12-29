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
    fun c(name: String): Int = colors[name] ?: FALLBACK
    fun d(name: String): Float = dims[name] ?: 0f
    fun px(dp: Float): Float = dp * density

    val light: Boolean get() = id == "win95"

    companion object {
        private const val FALLBACK = 0xFFFF00FF.toInt()
        private val COLOR_NAMES: Array<String> = ThemeAttrIds.colorNames
        private val DIM_NAMES: Array<String> = ThemeAttrIds.dimNames

        @Volatile
        private var cached: ThemeTokens? = null

        /**
         * Style of the theme most recently resolved from a Context. Drawables
         * inflated without an explicit theme fall back to it instead of
         * rendering with an empty palette.
         */
        @Volatile
        private var activeStyle: Int = R.style.Theme_PCRemote

        fun get(context: Context, theme: Resources.Theme? = null): ThemeTokens {
            val t = theme ?: context.theme
            activeStyle = Themes.entry(currentThemeId(t)).styleRes
            return get(context.resources, t)
        }

        fun get(res: Resources, theme: Resources.Theme?): ThemeTokens {
            val density = res.displayMetrics.density
            val t = theme ?: res.newTheme().apply { applyStyle(activeStyle, true) }
            val id = currentThemeId(t)
            cached?.let { if (it.id == id && it.density == density) return it }
            synchronized(this) {
                cached?.let { if (it.id == id && it.density == density) return it }
                val tokens = load(res, t, id, density)
                cached = tokens
                return tokens
            }
        }

        private fun currentThemeId(theme: Resources.Theme): String {
            val ta = theme.obtainStyledAttributes(intArrayOf(ThemeAttrIds.themeId))
            return try {
                Themes.normalize(ta.getString(0))
            } finally {
                ta.recycle()
            }
        }

        private fun load(
            res: Resources,
            theme: Resources.Theme,
            id: String,
            density: Float,
        ): ThemeTokens {
            val tv = TypedValue()
            val colors = HashMap<String, Int>(COLOR_NAMES.size * 2)
            for (i in COLOR_NAMES.indices) {
                val ok = theme.resolveAttribute(ThemeAttrIds.colors[i], tv, true)
                colors[COLOR_NAMES[i]] = when {
                    !ok -> FALLBACK
                    tv.resourceId != 0 -> res.getColor(tv.resourceId, theme)
                    else -> tv.data
                }
            }
            val dims = HashMap<String, Float>(DIM_NAMES.size * 2)
            for (i in DIM_NAMES.indices) {
                val ok = theme.resolveAttribute(ThemeAttrIds.dims[i], tv, true)
                dims[DIM_NAMES[i]] = when {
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
