package com.pcremote.app

import android.content.Context
import android.util.AttributeSet
import android.widget.ProgressBar

/**
 * ProgressBar subclass used by the generated per-theme dashboards for gauges
 * and equalizers. It accepts the same `tb_*` attributes as [ThemeBarDrawable]
 * and can create the matching progress drawable when none was set in XML.
 */
class ThemedBar @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = android.R.attr.progressBarStyleHorizontal,
) : ProgressBar(context, attrs, defStyleAttr) {

    init {
        if (attrs != null) {
            val ta = context.obtainStyledAttributes(attrs, R.styleable.ThemeBarDrawable)
            val mode = ta.getString(R.styleable.ThemeBarDrawable_tb_mode)
            val tone = ta.getString(R.styleable.ThemeBarDrawable_tb_tone) ?: "primary"
            val label = ta.getBoolean(R.styleable.ThemeBarDrawable_tb_label, false)
            ta.recycle()
            if (mode != null && progressDrawable == null) {
                progressDrawable = ThemeBarDrawable(context, tone, mode, label)
            }
        }
    }
}
