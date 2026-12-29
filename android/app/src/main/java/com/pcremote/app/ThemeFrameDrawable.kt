package com.pcremote.app

import android.content.Context
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.drawable.Drawable
import android.util.AttributeSet

/**
 * Background drawable used by every `bg_*` resource. The XML only names a role
 * (`card`, `button_primary`, `power_danger`, ...); the actual look is painted by
 * [ThemeDraw.drawFrame] according to the active theme so all 10 themes get
 * bespoke cards, bevels, brackets, chamfers, pills and buttons.
 */
class ThemeFrameDrawable : Drawable {
    private var role: String = "card"
    private var focused: Boolean = false
    private var ctx: Context? = null
    private var tokens: ThemeTokens? = null

    constructor() : super()

    constructor(context: Context, attrs: AttributeSet?) : super() {
        ctx = context
        val ta = context.obtainStyledAttributes(attrs, R.styleable.ThemeFrameDrawable)
        role = ta.getString(R.styleable.ThemeFrameDrawable_tf_role) ?: "card"
        focused = ta.getBoolean(R.styleable.ThemeFrameDrawable_tf_focus, false)
        ta.recycle()
    }

    /** Used for drawables created in code. */
    fun setup(context: Context, role: String, focused: Boolean = false) {
        this.ctx = context
        this.role = role
        this.focused = focused
        this.tokens = null
        invalidateSelf()
    }

    override fun draw(canvas: Canvas) {
        val context = ctx ?: return
        val tk = tokens ?: ThemeTokens.get(context).also { tokens = it }
        ThemeDraw.drawFrame(canvas, bounds, role, focused, tk)
    }

    override fun getOpacity(): Int = PixelFormat.TRANSLUCENT

    override fun setAlpha(alpha: Int) {}

    override fun setColorFilter(colorFilter: ColorFilter?) {}

    override fun getPadding(padding: Rect): Boolean = false

    override fun isStateful(): Boolean = false
}
