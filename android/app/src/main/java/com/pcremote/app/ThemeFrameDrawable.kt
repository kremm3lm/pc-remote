package com.pcremote.app

import android.content.Context
import android.content.res.Resources
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.drawable.Drawable
import android.util.AttributeSet
import org.xmlpull.v1.XmlPullParser

/**
 * Background drawable used by every `bg_*` resource. The XML only names a role
 * (`card`, `button_primary`, `power_danger`, ...); the actual look is painted by
 * [ThemeDraw.drawFrame] according to the active theme so all 10 themes get
 * bespoke cards, bevels, brackets, chamfers, pills and buttons.
 *
 * Android inflates XML-root drawables through the no-arg constructor followed
 * by [inflate], so the role and the Resources/Theme used to resolve palette
 * tokens are captured there (never only in the Context constructor).
 */
class ThemeFrameDrawable : Drawable {
    private var role: String = "card"
    private var focused: Boolean = false
    private var ctx: Context? = null
    private var res: Resources? = null
    private var theme: Resources.Theme? = null
    private var tokens: ThemeTokens? = null

    constructor() : super()

    constructor(context: Context, attrs: AttributeSet?) : super() {
        ctx = context
        res = context.resources
        theme = context.theme
        readAttrs(context.resources, context.theme, attrs)
    }

    override fun inflate(r: Resources, parser: XmlPullParser, attrs: AttributeSet, theme: Resources.Theme?) {
        super.inflate(r, parser, attrs, theme)
        ctx = null
        res = r
        this.theme = theme
        tokens = null
        readAttrs(r, theme, attrs)
    }

    /** Used for drawables created in code. */
    fun setup(context: Context, role: String, focused: Boolean = false) {
        this.ctx = context
        this.res = context.resources
        this.theme = context.theme
        this.role = role
        this.focused = focused
        this.tokens = null
        invalidateSelf()
    }

    private fun readAttrs(r: Resources, theme: Resources.Theme?, attrs: AttributeSet?) {
        if (attrs == null) return
        val ta = if (theme != null) {
            theme.obtainStyledAttributes(attrs, R.styleable.ThemeFrameDrawable, 0, 0)
        } else {
            r.obtainAttributes(attrs, R.styleable.ThemeFrameDrawable)
        }
        try {
            role = ta.getString(R.styleable.ThemeFrameDrawable_tf_role) ?: role
            focused = ta.getBoolean(R.styleable.ThemeFrameDrawable_tf_focus, focused)
        } finally {
            ta.recycle()
        }
    }

    private fun resolveTokens(): ThemeTokens? {
        tokens?.let { return it }
        val r = res
        val tk = when {
            r != null -> ThemeTokens.get(r, theme)
            ctx != null -> ThemeTokens.get(ctx!!)
            else -> null
        }
        if (tk != null) tokens = tk
        return tk
    }

    override fun draw(canvas: Canvas) {
        val tk = resolveTokens() ?: return
        ThemeDraw.drawFrame(canvas, bounds, role, focused, tk)
    }

    override fun getOpacity(): Int = PixelFormat.TRANSLUCENT

    override fun setAlpha(alpha: Int) {}

    override fun setColorFilter(colorFilter: ColorFilter?) {}

    override fun getPadding(padding: Rect): Boolean = false

    override fun isStateful(): Boolean = false
}
