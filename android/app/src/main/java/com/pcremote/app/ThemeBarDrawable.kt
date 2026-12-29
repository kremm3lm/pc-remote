package com.pcremote.app

import android.content.Context
import android.content.res.Resources
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.SweepGradient
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.util.AttributeSet
import com.pcremote.app.ThemeDraw as D
import org.xmlpull.v1.XmlPullParser
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Theme-aware progress renderer used as `progressDrawable` on every ProgressBar.
 *
 *  - mode "bar":       horizontal meter (segmented blocks, brackets, bevels, ...)
 *  - mode "ring":      circular gauge with the centered percentage label
 *  - mode "equalizer": vertical spectrum bars (Synthwave / Cyberpunk dashboards)
 *
 * The fill fraction comes from the standard Drawable level (0..10000) set by
 * ProgressBar, so it keeps working with the existing severity logic.
 */
class ThemeBarDrawable : Drawable {
    private var tone: String = "primary"
    private var mode: String = "bar"
    private var label: Boolean = false
    private var ctx: Context? = null
    private var res: Resources? = null
    private var theme: Resources.Theme? = null
    private var tk: ThemeTokens? = null
    private companion object { const val MAX_LEVEL = 10000 }

    constructor() : super()

    constructor(context: Context, attrs: AttributeSet?) : super() {
        ctx = context
        res = context.resources
        theme = context.theme
        readAttrs(context.resources, context.theme, attrs)
    }

    constructor(context: Context, tone: String, mode: String, label: Boolean) : super() {
        this.ctx = context
        this.res = context.resources
        this.theme = context.theme
        this.tone = tone
        this.mode = mode
        this.label = label
    }

    /** XML-root drawables are created through the no-arg constructor, then inflated here. */
    override fun inflate(r: Resources, parser: XmlPullParser, attrs: AttributeSet, theme: Resources.Theme?) {
        super.inflate(r, parser, attrs, theme)
        ctx = null
        res = r
        this.theme = theme
        tk = null
        readAttrs(r, theme, attrs)
    }

    private fun readAttrs(r: Resources, theme: Resources.Theme?, attrs: AttributeSet?) {
        if (attrs == null) return
        val ta = if (theme != null) {
            theme.obtainStyledAttributes(attrs, R.styleable.ThemeBarDrawable, 0, 0)
        } else {
            r.obtainAttributes(attrs, R.styleable.ThemeBarDrawable)
        }
        try {
            tone = ta.getString(R.styleable.ThemeBarDrawable_tb_tone) ?: tone
            mode = ta.getString(R.styleable.ThemeBarDrawable_tb_mode) ?: mode
            label = ta.getBoolean(R.styleable.ThemeBarDrawable_tb_label, label)
        } finally {
            ta.recycle()
        }
    }

    val toneName: String get() = tone
    val modeName: String get() = mode
    val hasLabel: Boolean get() = label

    private fun resolveTokens(): ThemeTokens? {
        tk?.let { return it }
        val r = res
        val t = when {
            r != null -> ThemeTokens.get(r, theme)
            ctx != null -> ThemeTokens.get(ctx!!)
            else -> null
        }
        if (t != null) tk = t
        return t
    }

    override fun draw(canvas: Canvas) {
        val b = bounds
        if (b.width() <= 0 || b.height() <= 0) return
        val tk = resolveTokens() ?: return
        val frac = (level.coerceIn(0, MAX_LEVEL)).toFloat() / MAX_LEVEL
        canvas.save()
        canvas.translate(b.left.toFloat(), b.top.toFloat())
        val r = RectF(0f, 0f, b.width().toFloat(), b.height().toFloat())
        when (mode) {
            "ring" -> drawRing(canvas, r, tk, frac)
            "equalizer" -> drawEqualizer(canvas, r, tk, frac)
            else -> drawBar(canvas, r, tk, frac)
        }
        canvas.restore()
    }

    private fun colors(tk: ThemeTokens): Pair<Int, Int> = when (tone) {
        "cyan" -> tk.c("bar_cyan_start") to tk.c("bar_cyan_end")
        "emerald" -> tk.c("bar_emerald_start") to tk.c("bar_emerald_end")
        "amber" -> tk.c("bar_amber_start") to tk.c("bar_amber_end")
        "rose" -> tk.c("bar_rose_start") to tk.c("bar_rose_end")
        else -> tk.c("bar_cyan_start") to tk.c("bar_cyan_end")
    }

    // ------------------------------------------------------------------- bar
    private fun drawBar(c: Canvas, r: RectF, tk: ThemeTokens, frac: Float) {
        val u = tk.density
        val (start, end) = colors(tk)
        val bright = tk.c("white")
        when (tk.id) {
            "matrix" -> {
                val brk = 5f * u
                val left = r.left + brk
                val right = r.right - brk
                val gap = 2f * u
                val cell = max(4f * u, 9f * u)
                val count = max(1, ((right - left + gap) / (cell + gap)).toInt())
                val fcells = (frac * count + 0.0001f)
                for (i in 0 until count) {
                    val x = left + i * (cell + gap)
                    val on = i < fcells.toInt()
                    val partial = on && i == fcells.toInt() - 1 && frac < 1f
                    val col = when {
                        on -> mixColors(start, end, if (count > 1) i / (count - 1f) else 0f)
                        else -> mist(tk.c("bar_bg"), 0.75f)
                    }
                    D.rectFill(c, x, r.top + 1f * u, x + cell, r.bottom - 1f * u, col)
                    if (partial) {
                        val w = cell * (fcells - fcells.toInt().toFloat())
                        D.rectFill(c, x, r.top + 1f * u, x + max(2f * u, w), r.bottom - 1f * u, D.brighten(col, 0.25f))
                    }
                }
                // Tiny tick marks above the meter, as on the reference HUD.
                var x = left
                while (x < right) {
                    D.rectFill(c, x, r.top, x + 1f * u, r.top + 1.5f * u, D.a(end, 0.45f))
                    x += 12f * u
                }
                bracket(c, r.left, r, end, u)
                bracketR(c, r.right, r, end, u)
            }
            "glass" -> {
                val rad = r.height() / 2f
                D.rrFill(c, r, rad, D.a(tk.c("bar_bg"), 0.65f))
                if (frac > 0.001f) {
                    val fr = RectF(r.left, r.top, r.left + max(r.height(), r.width() * frac), r.bottom)
                    val path = Path().apply { addRoundRect(fr, rad, rad, Path.Direction.CW) }
                    D.glowPath(c, path, D.a(end, 0.35f), 0f, 2.5f * u)
                    D.rrGradient(c, fr, rad, intArrayOf(start, end, D.brighten(end, 0.35f)), vertical = true)
                    D.rrStroke(c, D.inset(fr, 1f * u), rad, D.a(bright, 0.28f), 1f * u)
                    D.dot(c, fr.right - rad, fr.centerY(), rad * 0.45f, D.a(bright, 0.75f))
                }
            }
            "dos" -> {
                val gap = 3f * u
                val cellW = 10f * u
                val count = max(1, ((r.width() + gap) / (cellW + gap)).toInt())
                val filled = (frac * count).roundToInt().coerceIn(0, count)
                for (i in 0 until count) {
                    val x = r.left + i * (cellW + gap)
                    val on = i < filled
                    val col = if (on) mixColors(start, end, if (count > 1) i / (count - 1f) else 0f) else 0xFF2B2B2B.toInt()
                    D.rectFill(c, x, r.top + 1f * u, x + cellW, r.bottom - 1f * u, col)
                }
            }
            "pixel" -> {
                val gap = 2.5f * u
                val cellW = 7f * u
                val count = max(1, ((r.width() + gap) / (cellW + gap)).toInt())
                val filled = (frac * count + 0.0001f)
                for (i in 0 until count) {
                    val x = r.left + i * (cellW + gap)
                    val col = if (i < filled.toInt()) end else D.a(tk.c("bar_bg"), 0.9f)
                    D.rectFill(c, x, r.top + 1f * u, x + cellW, r.bottom - 1f * u, col)
                    if (i == filled.toInt() - 1 && frac < 1f) {
                        val w = cellW * (filled - filled.toInt().toFloat())
                        D.rectFill(c, x, r.top + 1f * u, x + max(1.5f * u, w), r.bottom - 1f * u, bright)
                    }
                }
            }
            "tactical" -> {
                val cut = 4f * u
                val track = D.chamfer(r, cut, tl = true, tr = false, br = true, bl = false)
                D.pathFill(c, track, D.darken(tk.c("bar_bg"), 0.25f))
                if (frac > 0.001f) {
                    val fr = RectF(r.left, r.top, r.left + max(cut * 2f, r.width() * frac), r.bottom)
                    val fillP = D.chamfer(fr, cut, tl = true, tr = false, br = true, bl = false)
                    D.glowPath(c, fillP, D.a(end, 0.4f), 0f, 2.4f * u)
                    D.pathGradient(c, fillP, r, intArrayOf(start, end))
                    D.diagonalStripes(c, fillP, fr, D.a(bright, 0.14f), 3.5f * u)
                }
                D.pathStroke(c, track, D.a(end, 0.45f), 1f * u)
            }
            "win95" -> {
                // Sunken field with rectangular colored blocks (classic progress).
                D.bevel(c, r, raised = false, fillColor = 0xFFC0C0C0.toInt(), u = u)
                val inner = D.inset(r, 3f * u)
                if (inner.width() <= 0f || inner.height() <= 0f) return
                val gap = 2f * u
                val cellW = 9f * u
                val count = max(1, ((inner.width() + gap) / (cellW + gap)).toInt())
                val filled = (frac * count).roundToInt().coerceIn(0, count)
                for (i in 0 until count) {
                    val x = inner.left + i * (cellW + gap)
                    if (i < filled) {
                        val col = mixColors(start, end, if (count > 1) i / (count - 1f) else 0f)
                        D.rectFill(c, x, inner.top, x + cellW, inner.bottom, col)
                    }
                }
            }
            "cockpit" -> {
                val rad = min(3f * u, r.height() / 2f)
                val track = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, track, D.a(tk.c("stroke"), 0.6f), 1f * u, 1.5f * u)
                D.rrFill(c, r, rad, D.darken(tk.c("bar_bg"), 0.35f))
                if (frac > 0.001f) {
                    val fr = RectF(r.left, r.top, r.left + max(rad * 2f, r.width() * frac), r.bottom)
                    val p = Path().apply { addRoundRect(fr, rad, rad, Path.Direction.CW) }
                    D.glowPath(c, p, D.a(end, 0.28f), 0f, 2f * u)
                    D.rrGradient(c, fr, rad, intArrayOf(start, end, D.brighten(end, 0.3f)))
                    // indicator line at the leading edge
                    D.rectFill(c, fr.right - 2f * u, fr.top - 2f * u, fr.right, fr.bottom + 2f * u, bright)
                }
                // ruler ticks
                var x = r.left + 6f * u
                while (x < r.right - 2f * u) {
                    D.rectFill(c, x, r.bottom - 2f * u, x + 1f * u, r.bottom, D.a(bright, 0.28f))
                    x += 8f * u
                }
            }
            "synthwave" -> {
                val rad = r.height() / 2f
                D.rrFill(c, r, rad, D.a(D.darken(tk.c("bar_bg"), 0.2f), 0.9f))
                if (frac > 0.001f) {
                    val fr = RectF(r.left, r.top, r.left + max(r.height(), r.width() * frac), r.bottom)
                    val p = Path().apply { addRoundRect(fr, rad, rad, Path.Direction.CW) }
                    val c0 = if (tone == "amber") tk.c("primary") else start
                    val c1 = if (tone == "amber") end else tk.c("cyan")
                    D.glowPath(c, p, D.a(c0, 0.42f), 0f, 3f * u)
                    D.rrGradient(c, fr, rad, intArrayOf(c0, c1), vertical = false)
                    D.rrStroke(c, D.inset(fr, 1f * u), rad, D.a(bright, 0.35f), 1f * u)
                }
            }
            "cyber" -> {
                val cut = 4f * u
                val track = D.chamfer(r, cut, tl = true, tr = false, br = true, bl = false)
                D.pathFill(c, track, D.darken(tk.c("bar_bg"), 0.3f))
                // faint grid divisions
                var x = r.left + 10f * u
                while (x < r.right - 4f * u) {
                    D.rectFill(c, x, r.top + 1f * u, x + 1f * u, r.bottom - 1f * u, D.a(bright, 0.07f))
                    x += 10f * u
                }
                if (frac > 0.001f) {
                    val fw = r.width() * frac
                    val gap = 2f * u
                    val cellW = 8f * u
                    val n = max(1, (fw / (cellW + gap)).toInt())
                    for (i in 0 until n) {
                        val x0 = r.left + i * (cellW + gap)
                        val x1 = min(x0 + cellW, r.left + fw)
                        if (x1 <= x0) continue
                        val col = mixColors(start, end, if (n > 1) i / (n - 1f) else 0f)
                        val cellRect = RectF(x0, r.top + 1.5f * u, x1, r.bottom - 1.5f * u)
                        D.pathFill(c, D.chamfer(cellRect, 2f * u, tl = true, tr = false, br = true, bl = false), col)
                    }
                    D.glowLine(c, r.left + fw, r.top + 1f * u, r.left + fw, r.bottom - 1f * u, bright, 1.5f * u, 2f * u)
                }
                D.pathStroke(c, track, D.a(tk.c("primary"), 0.5f), 1f * u)
            }
            else -> {
                val rad = min(tk.px(tk.d("radius_progress")), r.height() / 2f)
                D.rrFill(c, r, rad, tk.c("bar_bg"))
                if (frac > 0.001f) {
                    val fr = RectF(r.left, r.top, r.left + max(rad * 2f, r.width() * frac), r.bottom)
                    D.rrGradient(c, fr, rad, intArrayOf(start, end))
                    D.rrStroke(c, D.inset(fr, 0.5f * u), rad, D.a(bright, 0.22f), 1f * u)
                }
            }
        }
    }

    private fun mist(c: Int, alpha: Float): Int = D.a(c, alpha)

    private fun bracket(c: Canvas, x: Float, r: RectF, color: Int, u: Float) {
        val w = 1.8f * u
        val len = min(r.height() * 0.9f, 12f * u)
        D.line(c, x + w, r.top + 1f * u, x + w, r.bottom - 1f * u, color, w)
        D.line(c, x, r.top + 1f * u, x + len * 0.45f, r.top + 1f * u, color, w)
        D.line(c, x, r.bottom - 1f * u, x + len * 0.45f, r.bottom - 1f * u, color, w)
    }

    private fun bracketR(c: Canvas, x: Float, r: RectF, color: Int, u: Float) {
        val w = 1.8f * u
        val len = min(r.height() * 0.9f, 12f * u)
        D.line(c, x - w, r.top + 1f * u, x - w, r.bottom - 1f * u, color, w)
        D.line(c, x, r.top + 1f * u, x - len * 0.45f, r.top + 1f * u, color, w)
        D.line(c, x, r.bottom - 1f * u, x - len * 0.45f, r.bottom - 1f * u, color, w)
    }

    // ------------------------------------------------------------------ ring
    private fun drawRing(c: Canvas, r: RectF, tk: ThemeTokens, frac: Float) {
        val u = tk.density
        val size = min(r.width(), r.height())
        val cx = r.left + r.width() / 2f
        val cy = r.top + r.height() / 2f
        val stroke = max(5f * u, size * 0.085f)
        val radius = size / 2f - stroke * 1.35f
        val box = RectF(cx - radius, cy - radius, cx + radius, cy + radius)
        val (start, end) = colors(tk)
        val trackColor = when (tk.id) {
            "win95" -> 0xFF808080.toInt()
            "glass" -> D.a(tk.c("white"), 0.12f)
            "cockpit" -> D.a(tk.c("stroke"), 0.9f)
            else -> D.a(tk.c("bar_bg"), 0.95f)
        }
        val accent = when (tone) {
            "amber" -> tk.c("warning")
            "rose" -> tk.c("danger")
            "emerald" -> tk.c("emerald_bright")
            "cyan" -> tk.c("cyan")
            else -> tk.c("primary")
        }
        when (tk.id) {
            "matrix", "cyber", "tactical" -> {
                // Segmented tick ring: 40 ticks, lit proportional to the value.
                val ticks = 40
                val gap = 0.28f
                for (i in 0 until ticks) {
                    val a0 = -90f + i * (360f / ticks)
                    val a1 = a0 + (360f / ticks) - gap * (360f / ticks)
                    val on = i < (frac * ticks).roundToInt()
                    val col = if (on) mixColors(start, end, i / (ticks - 1f)) else trackColor
                    c.drawArc(box, a0, a1 - a0, false, D.stroke(col, stroke * if (tk.id == "cyber") 0.95f else 0.72f))
                }
                if (tk.id == "tactical") D.glowLine(c, cx, cy - radius - stroke, cx, cy - radius + stroke, accent, 1.4f * u, 2f * u)
            }
            "win95" -> {
                // Classic bevel ring: grey track plus thick navy arc.
                c.drawCircle(cx, cy, radius, D.stroke(trackColor, stroke))
                c.drawCircle(cx, cy, radius + stroke / 2f, D.stroke(0xFF000000.toInt(), 1f * u))
                c.drawCircle(cx, cy, radius - stroke / 2f, D.stroke(0xFFFFFFFF.toInt(), 1f * u))
                if (frac > 0.001f) c.drawArc(box, -90f, 360f * frac, false, D.stroke(start, stroke))
            }
            "dos" -> {
                c.drawCircle(cx, cy, radius, D.stroke(0xFF3A3A3A.toInt(), stroke))
                if (frac > 0.001f) {
                    val sweep = 360f * frac
                    val segs = max(1, (sweep / 10f).roundToInt())
                    for (i in 0 until segs) {
                        c.drawArc(box, -90f + i * (sweep / segs) + 1f, sweep / segs - 2.2f, false, D.stroke(end, stroke * 0.9f))
                    }
                }
            }
            "glass", "synthwave", "cockpit" -> {
                c.drawCircle(cx, cy, radius, D.stroke(trackColor, stroke))
                if (frac > 0.001f) {
                    val paint = D.stroke(end, stroke).apply { strokeCap = Paint.Cap.ROUND }
                    if (tk.id == "synthwave") {
                        paint.shader = SweepGradient(cx, cy, intArrayOf(tk.c("primary"), tk.c("cyan"), tk.c("primary")), floatArrayOf(0f, 0.5f, 1f))
                    } else if (tk.id == "cockpit") {
                        paint.shader = SweepGradient(cx, cy, intArrayOf(end, accent, tk.c("danger"), end), floatArrayOf(0f, 0.55f, 0.85f, 1f))
                    }
                    if (tk.id != "win95") {
                        val glowPaint = D.stroke(D.a(accent, 0.20f), stroke + 4f * u).apply { strokeCap = Paint.Cap.ROUND }
                        c.drawArc(box, -90f, 360f * frac, false, glowPaint)
                    }
                    c.drawArc(box, -90f, 360f * frac, false, paint)
                    paint.shader = null
                }
                if (tk.id == "cockpit") {
                    // radial tick marks around the dial
                    for (i in 0 until 36) {
                        val ang = Math.toRadians((-90 + i * 10).toDouble())
                        val r0 = radius + stroke * 0.72f
                        val r1 = radius + stroke * (if (i % 3 == 0) 1.08f else 0.94f)
                        val col = when {
                            i >= 30 -> D.a(tk.c("danger"), 0.85f)
                            i >= 21 -> D.a(tk.c("warning"), 0.8f)
                            else -> D.a(tk.c("text_muted"), 0.7f)
                        }
                        D.line(
                            c,
                            cx + (cos(ang) * r0).toFloat(), cy + (sin(ang) * r0).toFloat(),
                            cx + (cos(ang) * r1).toFloat(), cy + (sin(ang) * r1).toFloat(),
                            col, 1.2f * u,
                        )
                    }
                }
            }
            "pixel" -> {
                c.drawCircle(cx, cy, radius, D.stroke(trackColor, stroke))
                if (frac > 0.001f) c.drawArc(box, -90f, 360f * frac, false, D.stroke(end, stroke))
            }
            else -> { // obsidian
                c.drawCircle(cx, cy, radius, D.stroke(trackColor, stroke))
                if (frac > 0.001f) {
                    val p = D.stroke(end, stroke).apply { strokeCap = Paint.Cap.ROUND }
                    if (tone == "amber" || tone == "rose") {
                        p.shader = SweepGradient(cx, cy, intArrayOf(start, end), floatArrayOf(0f, 1f))
                    }
                    c.drawArc(box, -90f, 360f * frac, false, p)
                    p.shader = null
                }
            }
        }
        if (label) {
            val text = "${(frac * 100f).roundToInt()}%"
            val tp = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                // Glass / Cockpit dials print the percentage in the gauge's own accent colour.
                color = if (tk.id == "win95") 0xFF000000.toInt() else accent
                textAlign = Paint.Align.CENTER
                textSize = radius * 0.62f
                typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
                isFakeBoldText = true
            }
            val baseY = cy - (tp.descent() + tp.ascent()) / 2f
            c.drawText(text, cx, baseY, tp)
            if (tk.id == "synthwave") {
                val sub = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = D.a(tk.c("cyan"), 0.85f)
                    textAlign = Paint.Align.CENTER
                    textSize = radius * 0.20f
                    typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
                }
                c.drawText(tone.uppercase(), cx, cy + radius * 0.34f, sub)
            }
        }
    }

    // ------------------------------------------------------------- equalizer
    private fun drawEqualizer(c: Canvas, r: RectF, tk: ThemeTokens, frac: Float) {
        val u = tk.density
        val (start, end) = colors(tk)
        val profile = floatArrayOf(0.38f, 0.66f, 0.48f, 0.82f, 0.55f, 1f, 0.62f, 0.78f, 0.42f, 0.92f, 0.58f, 0.72f, 0.36f, 0.68f)
        val gap = 3f * u
        val n = max(6, min(profile.size, ((r.width() + gap) / (7f * u + gap)).toInt()))
        val bw = (r.width() - gap * (n - 1)) / n
        for (i in 0 until n) {
            val x = r.left + i * (bw + gap)
            val lvl = 0.14f + 0.86f * profile[i % profile.size] * (0.28f + 0.72f * frac)
            val bh = max(2f * u, r.height() * lvl.coerceIn(0f, 1f))
            val top = r.bottom - bh
            val p = mixColors(start, end, i / (n - 1f))
            // dim background track
            D.rectFill(c, x, r.top, x + bw, r.bottom, D.a(tk.c("bar_bg"), 0.35f))
            when (tk.id) {
                "cyber", "matrix", "pixel", "dos" -> {
                    // stacked mini blocks for a retro digital histogram
                    val bhCell = max(2.5f * u, 4f * u)
                    var y = r.bottom - bhCell
                    while (y > r.bottom - bh) {
                        D.rectFill(c, x, y, x + bw, y + bhCell * 0.72f, p)
                        y -= bhCell
                    }
                    D.rectFill(c, x, top, x + bw, top + 1.6f * u, D.brighten(p, 0.45f))
                }
                "synthwave" -> {
                    val bar = RectF(x, top, x + bw, r.bottom)
                    val path = Path().apply { addRoundRect(bar, bw / 2f, bw / 2f, Path.Direction.CW) }
                    D.glowPath(c, path, D.a(start, 0.35f), 0f, 2.4f * u)
                    D.pathGradient(c, path, bar, intArrayOf(tk.c("cyan"), tk.c("primary"), tk.c("warning")))
                    D.dot(c, x + bw / 2f, top + bw / 2f, bw * 0.35f, D.a(tk.c("white"), 0.85f))
                }
                "cockpit" -> {
                    D.rectFill(c, x, top, x + bw * 0.8f, r.bottom, p)
                    D.rectFill(c, x + bw * 0.8f, top - 2f * u, x + bw, top, tk.c("text_primary"))
                }
                else -> {
                    val bar = RectF(x, top, x + bw, r.bottom)
                    val rad = bw / 2f
                    D.rrGradient(c, bar, rad, intArrayOf(tk.c("cyan"), start, end))
                    D.dot(c, bar.centerX(), top + rad, rad * 0.55f, D.a(tk.c("white"), 0.8f))
                }
            }
        }
    }

    override fun getOpacity(): Int = PixelFormat.TRANSLUCENT

    override fun setAlpha(alpha: Int) {}

    override fun setColorFilter(colorFilter: ColorFilter?) {}

    override fun getPadding(padding: Rect): Boolean = false

    override fun onLevelChange(level: Int): Boolean {
        invalidateSelf()
        return true
    }
}
