package com.pcremote.app

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.util.AttributeSet
import android.view.View
import com.pcremote.app.ThemeDraw as D
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

/**
 * Decorative per-theme artwork used by the custom dashboards. The `ta_art`
 * attribute selects the picture; colours come from the active theme tokens.
 */
class ThemeArtView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0,
) : View(context, attrs, defStyleAttr) {

    private var art: String = ""
    private var tokens: ThemeTokens? = null

    init {
        if (attrs != null) {
            val ta = context.obtainStyledAttributes(attrs, R.styleable.ThemeArtView)
            art = ta.getString(R.styleable.ThemeArtView_ta_art) ?: ""
            ta.recycle()
        }
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        if (art.isEmpty() || width <= 0 || height <= 0) return
        val tk = tokens ?: ThemeTokens.get(context).also { tokens = it }
        canvas.save()
        canvas.translate(paddingLeft.toFloat(), paddingTop.toFloat())
        val w = (width - paddingLeft - paddingRight).toFloat()
        val h = (height - paddingTop - paddingBottom).toFloat()
        when (art) {
            "pixel_block" -> pixelBlock(canvas, w, h, tk)
            "palm_sun" -> palmSun(canvas, w, h, tk)
            "flag" -> flag(canvas, w, h, tk)
            "reticle" -> reticle(canvas, w, h, tk)
            "matrix_rain" -> matrixRain(canvas, w, h, tk)
            "circuit" -> circuit(canvas, w, h, tk)
            "histogram" -> histogram(canvas, w, h, tk)
            "crt" -> crt(canvas, w, h, tk)
            "gauge_cluster" -> gaugeCluster(canvas, w, h, tk)
            "sun_grid" -> sunGrid(canvas, w, h, tk)
            "w95_logo" -> w95Logo(canvas, w, h, tk)
            "atom" -> atom(canvas, w, h, tk)
            "terminal_face" -> terminalFace(canvas, w, h, tk)
        }
        canvas.restore()
    }

    // 10x7 pseudo-random dot matrix (Pixel theme hostname card).
    private fun pixelBlock(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val cols = 12
        val rows = 7
        val cell = min(w / cols, h / rows)
        val ox = (w - cell * cols) / 2f
        val oy = (h - cell * rows) / 2f
        val size = cell * 0.72f
        val bits = intArrayOf(
            0b00111100, 0b01000010, 0b10100101, 0b10000001,
            0b10100101, 0b10011001, 0b01000010, 0b00111100,
        )
        for (r in 0 until rows) {
            for (col in 0 until cols) {
                val rowBits = bits[(r + col / 4) % bits.size]
                val on = ((rowBits shr (col % 8)) and 1) == 1
                val edge = r == 0 || r == rows - 1 || col == 0 || col == cols - 1
                val color = when {
                    edge -> D.a(tk.c("text_primary"), 0.85f)
                    on -> D.a(tk.c("primary"), 0.9f)
                    else -> D.a(tk.c("text_muted"), 0.35f)
                }
                if (edge || on) {
                    D.rectFill(c, ox + col * cell, oy + r * cell, ox + col * cell + size, oy + r * cell + size, color)
                }
            }
        }
    }

    // Synthwave: striped sunset sun with palm trees.
    private fun palmSun(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val cx = w * 0.52f
        val cy = h * 0.50f
        val rad = min(w, h) * 0.40f
        val sun = RectF(cx - rad, cy - rad, cx + rad, cy + rad)
        // glow
        c.drawCircle(cx, cy, rad * 1.22f, D.fill(D.a(tk.c("primary"), 0.12f)))
        c.drawCircle(cx, cy, rad * 1.08f, D.fill(D.a(tk.c("primary"), 0.18f)))
        val sunPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = android.graphics.LinearGradient(0f, cy - rad, 0f, cy + rad,
                intArrayOf(0xFFFFE066.toInt(), tk.c("warning"), tk.c("primary")), null, android.graphics.Shader.TileMode.CLAMP)
        }
        c.drawCircle(cx, cy, rad, sunPaint)
        // horizontal cut-out stripes across the lower half of the sun
        val cuts = 6
        for (i in 0 until cuts) {
            val t = (i + 1) / (cuts + 1f)
            val y = cy - rad * 0.10f + t * rad * 1.05f
            val thickness = (1.5f + i * 1.1f) * u
            D.rectFill(c, cx - rad - 2f * u, y, cx + rad + 2f * u, y + thickness, 0xFF1A0B33.toInt())
        }
        // horizon
        D.line(c, w * 0.02f, cy + rad * 0.92f, w * 0.98f, cy + rad * 0.92f, D.a(tk.c("cyan"), 0.7f), 1.5f * u)
        // palm silhouettes (left and right)
        palm(c, w * 0.16f, cy + rad * 0.85f, h * 0.80f, tk)
        palm(c, w * 0.88f, cy + rad * 0.85f, h * 0.72f, tk)
    }

    private fun palm(c: Canvas, x: Float, baseY: Float, height: Float, tk: ThemeTokens) {
        val u = tk.density
        val ink = 0xFF140627.toInt()
        val topY = baseY - height
        // curved trunk
        val trunk = Path().apply {
            moveTo(x - 3f * u, baseY)
            quadTo(x - 2f * u, baseY - height * 0.5f, x, topY)
            lineTo(x + 3f * u, topY)
            quadTo(x + 2f * u, baseY - height * 0.5f, x + 5f * u, baseY)
            close()
        }
        c.drawPath(trunk, D.fill(ink))
        // fronds
        val leaf = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = ink
            style = Paint.Style.STROKE
            strokeWidth = 3f * u
            strokeCap = Paint.Cap.ROUND
        }
        val dirs = floatArrayOf(-2.6f, -2.0f, -1.45f, -0.7f, -0.15f)
        val len = height * 0.30f
        for (d in dirs) {
            val ex = x + cos(d) * len
            val ey = topY + sin(d) * len * 0.75f + len * 0.28f
            val mx = (x + ex) / 2f
            val my = min(topY, ey) - len * 0.22f
            val path = Path().apply {
                moveTo(x, topY)
                quadTo(mx, my, ex, ey)
            }
            c.drawPath(path, leaf)
            // hanging leaflets
            val steps = 4
            for (i in 1..steps) {
                val t = i / (steps + 1f)
                val px = (1 - t) * (1 - t) * x + 2 * (1 - t) * t * mx + t * t * ex
                val py = (1 - t) * (1 - t) * topY + 2 * (1 - t) * t * my + t * t * ey
                D.line(c, px, py, px + (ex - x) * 0.05f, py + len * 0.28f, ink, 1.8f * u, Paint.Cap.ROUND)
            }
        }
    }

    // Windows 95 waving flag (four colour panes).
    private fun flag(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val fw = min(w * 0.78f, h * 0.95f)
        val fh = fw * 0.80f
        val ox = (w - fw) / 2f
        val oy = (h - fh) / 2f
        val cols = intArrayOf(0xFFF25022.toInt(), 0xFF7FBA00.toInt(), 0xFF00A4EF.toInt(), 0xFFFFB900.toInt())
        val quad = floatArrayOf(0f, 0f, 0.46f, 0.05f, 0.46f, 0.44f, 0f, 0.46f)
        for (i in 0 until 4) {
            val qx = i % 2
            val qy = i / 2
            val path = Path()
            val pts = floatArrayOf(
                0f, 0f, 0.46f, 0.07f, 0.46f, 0.45f, 0f, 0.45f,
            )
            for (k in 0 until 4) {
                val px = ox + (qx * 0.50f + pts[k * 2] * 0.94f) * fw
                val py = oy + (qy * 0.50f + pts[k * 2 + 1] * 0.94f) * fh
                // wave distortion
                val wave = sin((px - ox) / fw * 6.5f) * fh * 0.045f
                if (k == 0) path.moveTo(px, py + wave) else path.lineTo(px, py + wave)
            }
            path.close()
            c.drawPath(path, D.fill(cols[i]))
            c.drawPath(path, D.stroke(0xFF1A1A1A.toInt(), 1.2f * u))
        }
    }

    private fun w95Logo(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        flag(c, w, h, tk)
    }

    // Tactical radar reticle.
    private fun reticle(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val cx = w / 2f
        val cy = h / 2f
        val rad = min(w, h) * 0.42f
        val cyCol = tk.c("primary")
        for (f in floatArrayOf(0.36f, 0.68f, 1f)) {
            c.drawCircle(cx, cy, rad * f, D.stroke(D.a(cyCol, if (f == 1f) 0.85f else 0.4f), 1.4f * u))
        }
        D.line(c, cx - rad, cy, cx + rad, cy, D.a(cyCol, 0.55f), 1.2f * u)
        D.line(c, cx, cy - rad, cx, cy + rad, D.a(cyCol, 0.55f), 1.2f * u)
        // sweep wedge
        val wedge = Path().apply {
            moveTo(cx, cy)
            arcTo(RectF(cx - rad, cy - rad, cx + rad, cy + rad), -70f, 55f, false)
            close()
        }
        c.drawPath(wedge, D.fill(D.a(cyCol, 0.16f)))
        D.line(c, cx, cy, cx + rad * cos(Math.toRadians(-15.0)).toFloat(), cy + rad * sin(Math.toRadians(-15.0)).toFloat(), cyCol, 1.6f * u)
        D.dot(c, cx + rad * 0.48f * cos(Math.toRadians(35.0)).toFloat(), cy + rad * 0.48f * sin(Math.toRadians(35.0)).toFloat(), 2.6f * u, tk.c("warning"))
        D.dot(c, cx - rad * 0.62f * cos(Math.toRadians(20.0)).toFloat(), cy - rad * 0.62f * sin(Math.toRadians(20.0)).toFloat(), 2f * u, tk.c("emerald_bright"))
        D.dot(c, cx, cy, 2f * u, cyCol)
    }

    // Matrix digital rain columns.
    private fun matrixRain(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val cols = 9
        val cell = w / cols
        val glyph = 3.2f * u
        val rain = intArrayOf(5, 2, 7, 4, 8, 3, 6, 1, 9, 4, 7, 2, 5, 8, 3, 6)
        for (col in 0 until cols) {
            val offset = rain[col % rain.size]
            val len = 4 + (col * 5) % 6
            for (row in 0 until len) {
                val y = ((offset + row) * cell * 0.82f) % (h - 2f * u)
                val t = row / len.toFloat()
                val color = if (row == len - 1) D.a(tk.c("text_primary"), 0.9f) else D.a(tk.c("primary"), 0.75f * (1f - t) + 0.12f)
                val x = col * cell + (cell - glyph) / 2f
                D.rectFill(c, x, y, x + glyph, y + glyph, color)
            }
        }
    }

    // Cyberpunk circuit traces.
    private fun circuit(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val yel = tk.c("primary")
        val cy = tk.c("cyan")
        val step = h / 5f
        val lines = arrayOf(
            floatArrayOf(0f, 1f, 0.22f, 1f, 0.26f, 0.5f, 0.46f, 0.5f, 0.5f, 0f),
            floatArrayOf(1f, 1.2f, 0.72f, 1.2f, 0.68f, 1.7f, 0.52f, 1.7f, 0.52f, 2.2f, 0.34f, 2.2f),
            floatArrayOf(0f, 2.4f, 0.18f, 2.4f, 0.24f, 2.9f, 0.42f, 2.9f, 0.46f, 2.4f, 0.66f, 2.4f, 0.7f, 1.9f, 1f, 1.9f),
            floatArrayOf(0f, 3.7f, 0.3f, 3.7f, 0.3f, 3.2f, 0.56f, 3.2f, 0.6f, 3.75f, 0.82f, 3.75f, 0.86f, 4.4f, 1f, 4.4f),
        )
        for ((idx, pts) in lines.withIndex()) {
            val path = Path()
            for (i in 0 until pts.size / 2) {
                val x = pts[i * 2] * w
                val y = pts[i * 2 + 1] * step
                if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            val col = if (idx % 2 == 0) D.a(yel, 0.42f) else D.a(cy, 0.42f)
            c.drawPath(path, D.stroke(col, 1.4f * u))
            // square nodes at both ends
            val sx = pts[0] * w
            val sy = pts[1] * step
            val ex = pts[pts.size - 2] * w
            val ey = pts[pts.size - 1] * step
            for ((x, y) in listOf(sx to sy, ex to ey)) {
                D.rectFill(c, x - 2f * u, y - 2f * u, x + 2f * u, y + 2f * u, col)
            }
        }
    }

    // Small mini bar chart.
    private fun histogram(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val vals = floatArrayOf(0.35f, 0.6f, 0.45f, 0.8f, 0.55f, 0.95f, 0.7f, 0.5f, 0.85f, 0.4f, 0.65f, 0.9f, 0.3f, 0.75f, 0.55f, 1f, 0.48f, 0.7f)
        val gap = 2.5f * u
        val bw = (w - gap * (vals.size - 1)) / vals.size
        for (i in vals.indices) {
            val x = i * (bw + gap)
            val bh = h * vals[i]
            val col = if (i % 4 == 3) tk.c("primary") else tk.c("cyan")
            D.rectFill(c, x, h - bh, x + bw, h, D.a(col, 0.85f))
            D.rectFill(c, x, h - bh, x + bw, h - bh + 1.4f * u, D.brighten(col, 0.5f))
        }
    }

    // Retro CRT prompt glyph.
    private fun crt(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val ink = tk.c("text_primary")
        val amber = tk.c("primary")
        val box = RectF(1f * u, 1f * u, w - 1f * u, h - 1f * u)
        c.drawRect(box, D.stroke(ink, 2f * u))
        val cp = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = ink
            textSize = h * 0.46f
            typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        }
        c.drawText(">_", w * 0.14f, h * 0.66f, cp)
        D.rectFill(c, w * 0.14f, h * 0.76f, w * 0.86f, h * 0.76f + 2f * u, amber)
        // scanlines
        var y = box.top + 3f * u
        while (y < box.bottom - 2f * u) {
            D.rectFill(c, box.left + 2f * u, y, box.right - 2f * u, y + 1f * u, D.a(0xFF000000.toInt(), 0.28f))
            y += 4f * u
        }
    }

    // Cockpit twin dials.
    private fun gaugeCluster(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val r = min(w / 2.3f, h * 0.46f)
        val cy = h / 2f
        drawDial(c, w * 0.27f, cy, r, 0.72f, tk.c("primary"), tk)
        drawDial(c, w * 0.73f, cy, r, 0.38f, tk.c("warning"), tk)
    }

    private fun drawDial(c: Canvas, cx: Float, cy: Float, radius: Float, frac: Float, accent: Int, tk: ThemeTokens) {
        val u = tk.density
        c.drawCircle(cx, cy, radius, D.fill(D.a(tk.c("bg_deep"), 0.9f)))
        c.drawCircle(cx, cy, radius, D.stroke(tk.c("stroke"), 2.5f * u))
        val box = RectF(cx - radius, cy - radius, cx + radius, cy + radius)
        for (i in 0 until 24) {
            val ang = Math.toRadians((-90 + i * 15).toDouble())
            val r0 = radius * 0.78f
            val r1 = radius * (if (i % 2 == 0) 0.92f else 0.86f)
            val col = when {
                i >= 20 -> D.a(tk.c("danger"), 0.9f)
                i >= 14 -> D.a(tk.c("warning"), 0.85f)
                else -> D.a(tk.c("text_muted"), 0.8f)
            }
            D.line(c, cx + cos(ang).toFloat() * r0, cy + sin(ang).toFloat() * r0, cx + cos(ang).toFloat() * r1, cy + sin(ang).toFloat() * r1, col, 1.3f * u)
        }
        val sweep = 240f * frac
        c.drawArc(RectF(cx - radius * 0.68f, cy - radius * 0.68f, cx + radius * 0.68f, cy + radius * 0.68f), 150f, sweep, false, D.stroke(accent, 3f * u))
        val ang = Math.toRadians((150 + sweep).toDouble())
        D.line(c, cx, cy, cx + cos(ang).toFloat() * radius * 0.62f, cy + sin(ang).toFloat() * radius * 0.62f, tk.c("text_primary"), 1.8f * u)
        D.dot(c, cx, cy, 3f * u, accent)
    }

    // Synthwave login/dashboard sun with neon grid horizon.
    private fun sunGrid(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val cx = w / 2f
        val cy = h * 0.45f
        val rad = min(w, h) * 0.34f
        c.drawCircle(cx, cy, rad * 1.3f, D.fill(D.a(tk.c("primary"), 0.10f)))
        val sunPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = android.graphics.LinearGradient(0f, cy - rad, 0f, cy + rad,
                intArrayOf(0xFFFFE066.toInt(), tk.c("warning"), tk.c("primary")), null, android.graphics.Shader.TileMode.CLAMP)
        }
        c.drawCircle(cx, cy, rad, sunPaint)
        for (i in 0 until 5) {
            val y = cy + rad * (0.08f + i * 0.16f)
            D.rectFill(c, cx - rad - 2f * u, y, cx + rad + 2f * u, y + (1.2f + i * 0.7f) * u, 0xFF1A0B33.toInt())
        }
        // perspective grid
        val horizon = h * 0.72f
        val gridColor = D.a(tk.c("cyan"), 0.55f)
        D.line(c, 0f, horizon, w, horizon, gridColor, 1.4f * u)
        for (i in -5..5) {
            D.line(c, cx + i * w * 0.04f, horizon, cx + i * w * 0.30f, h, gridColor, 1.1f * u)
        }
        for (i in 1..4) {
            val t = i / 4f
            val y = horizon + (h - horizon) * t * t
            D.line(c, 0f, y, w, y, gridColor, 1.1f * u)
        }
    }

    // React-atom style emblem (Aurora Glass / Obsidian).
    private fun atom(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        val u = tk.density
        val cx = w / 2f
        val cy = h / 2f
        val rx = min(w, h) * 0.42f
        val col = tk.c("cyan")
        for (ang in floatArrayOf(0f, 60f, 120f)) {
            c.save()
            c.rotate(ang, cx, cy)
            c.drawOval(RectF(cx - rx, cy - rx * 0.36f, cx + rx, cy + rx * 0.36f), D.stroke(D.a(col, 0.85f), 1.8f * u))
            c.restore()
        }
        D.dot(c, cx, cy, rx * 0.13f, tk.c("primary"))
    }

    private fun terminalFace(c: Canvas, w: Float, h: Float, tk: ThemeTokens) {
        crt(c, w, h, tk)
    }
}
