package com.pcremote.app

import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import kotlin.math.min

/**
 * Shared drawing primitives for the per-theme custom chrome. Colours and metrics
 * come from [ThemeTokens] (generated values/themes.xml) so the painter always
 * follows the active theme; the per-theme frame painters live in FramesA/FramesB.
 */
internal object ThemeDraw {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)

    fun p(): Paint {
        paint.reset()
        paint.isAntiAlias = true
        return paint
    }

    fun fill(color: Int): Paint = p().apply {
        style = Paint.Style.FILL
        this.color = color
    }

    fun stroke(color: Int, width: Float): Paint = p().apply {
        style = Paint.Style.STROKE
        this.color = color
        strokeWidth = width
        strokeCap = Paint.Cap.BUTT
    }

    fun brighten(c: Int, f: Float): Int = mixColors(c, 0xFFFFFFFF.toInt(), f)
    fun darken(c: Int, f: Float): Int = mixColors(c, 0xFF000000.toInt(), f)
    fun a(c: Int, f: Float): Int = withAlpha(c, f)

    fun rrFill(canvas: Canvas, r: RectF, radius: Float, color: Int) {
        canvas.drawRoundRect(r, radius, radius, fill(color))
    }

    fun rrStroke(canvas: Canvas, r: RectF, radius: Float, color: Int, width: Float) {
        canvas.drawRoundRect(r, radius, radius, stroke(color, width))
    }

    fun rectFill(canvas: Canvas, l: Float, t: Float, r: Float, b: Float, color: Int) {
        if (r > l && b > t) canvas.drawRect(l, t, r, b, fill(color))
    }

    fun rrGradient(
        canvas: Canvas,
        r: RectF,
        radius: Float,
        colors: IntArray,
        vertical: Boolean = true,
        positions: FloatArray? = null,
    ) {
        val shader = if (vertical) {
            if (positions != null) LinearGradient(r.left, r.top, r.left, r.bottom, colors, positions, Shader.TileMode.CLAMP)
            else LinearGradient(r.left, r.top, r.left, r.bottom, colors, null, Shader.TileMode.CLAMP)
        } else {
            if (positions != null) LinearGradient(r.left, r.top, r.right, r.top, colors, positions, Shader.TileMode.CLAMP)
            else LinearGradient(r.left, r.top, r.right, r.top, colors, null, Shader.TileMode.CLAMP)
        }
        canvas.drawRoundRect(r, radius, radius, p().apply {
            style = Paint.Style.FILL
            this.shader = shader
        })
    }

    fun pathGradient(canvas: Canvas, path: Path, r: RectF, colors: IntArray, positions: FloatArray? = null) {
        canvas.drawPath(path, p().apply {
            style = Paint.Style.FILL
            shader = LinearGradient(r.left, r.top, r.right, r.bottom, colors, positions, Shader.TileMode.CLAMP)
        })
    }

    fun pathFill(canvas: Canvas, path: Path, color: Int) {
        canvas.drawPath(path, fill(color))
    }

    fun pathStroke(canvas: Canvas, path: Path, color: Int, width: Float) {
        canvas.drawPath(path, stroke(color, width))
    }

    fun pathGradientStroke(canvas: Canvas, path: Path, r: RectF, colors: IntArray, width: Float, positions: FloatArray? = null) {
        canvas.drawPath(path, p().apply {
            style = Paint.Style.STROKE
            strokeWidth = width
            shader = LinearGradient(r.left, r.top, r.right, r.bottom, colors, positions, Shader.TileMode.CLAMP)
        })
    }

    fun rrGradientStroke(
        canvas: Canvas,
        r: RectF,
        radius: Float,
        colors: IntArray,
        width: Float,
        positions: FloatArray? = null,
        horizontal: Boolean = false,
    ) {
        val shader = if (horizontal) {
            LinearGradient(r.left, r.top, r.right, r.top, colors, positions, Shader.TileMode.CLAMP)
        } else {
            LinearGradient(r.left, r.top, r.right, r.bottom, colors, positions, Shader.TileMode.CLAMP)
        }
        canvas.drawRoundRect(r, radius, radius, p().apply {
            style = Paint.Style.STROKE
            strokeWidth = width
            this.shader = shader
        })
    }

    fun line(canvas: Canvas, x1: Float, y1: Float, x2: Float, y2: Float, color: Int, width: Float, cap: Paint.Cap = Paint.Cap.BUTT) {
        canvas.drawLine(x1, y1, x2, y2, stroke(color, width).apply { strokeCap = cap })
    }

    fun dot(canvas: Canvas, cx: Float, cy: Float, radius: Float, color: Int) {
        canvas.drawCircle(cx, cy, radius, fill(color))
    }

    fun inset(r: RectF, d: Float): RectF = RectF(r.left + d, r.top + d, r.right - d, r.bottom - d)

    fun insetRect(bounds: Rect, d: Float): RectF = RectF(bounds.left + d, bounds.top + d, bounds.right - d, bounds.bottom - d)

    /** Top-only rounded rectangle (bottom sheets). */
    fun topRoundedPath(r: RectF, radius: Float): Path {
        val rad = min(radius, min(r.width() / 2f, r.height() / 2f))
        val path = Path()
        path.moveTo(r.left, r.bottom)
        path.lineTo(r.left, r.top + rad)
        path.quadTo(r.left, r.top, r.left + rad, r.top)
        path.lineTo(r.right - rad, r.top)
        path.quadTo(r.right, r.top, r.right, r.top + rad)
        path.lineTo(r.right, r.bottom)
        path.close()
        return path
    }

    /** Chamfered (notched) rectangle used by Tactical HUD, Cyberpunk and small particles. */
    fun chamfer(r: RectF, cut: Float, tl: Boolean = true, tr: Boolean = false, br: Boolean = true, bl: Boolean = false): Path {
        val c = min(cut, min(r.width(), r.height()) / 2f).coerceAtLeast(0f)
        val path = Path()
        path.moveTo(r.left + if (tl) c else 0f, r.top)
        path.lineTo(r.right - if (tr) c else 0f, r.top)
        if (tr) path.lineTo(r.right, r.top + c)
        path.lineTo(r.right, r.bottom - if (br) c else 0f)
        if (br) path.lineTo(r.right - c, r.bottom)
        path.lineTo(r.left + if (bl) c else 0f, r.bottom)
        if (bl) path.lineTo(r.left, r.bottom - c)
        path.lineTo(r.left, r.top + if (tl) c else 0f)
        if (tl) path.lineTo(r.left + c, r.top)
        path.close()
        return path
    }

    /** L-shaped HUD corner brackets inside [r]. */
    fun cornerBrackets(canvas: Canvas, r: RectF, color: Int, len: Float, width: Float, inset: Float = 0f) {
        val l = r.left + inset
        val t = r.top + inset
        val rr = r.right - inset
        val b = r.bottom - inset
        val pt = stroke(color, width).apply { strokeCap = Paint.Cap.SQUARE }
        canvas.drawLine(l, t, l + len, t, pt)
        canvas.drawLine(l, t, l, t + len, pt)
        canvas.drawLine(rr, t, rr - len, t, pt)
        canvas.drawLine(rr, t, rr, t + len, pt)
        canvas.drawLine(l, b, l + len, b, pt)
        canvas.drawLine(l, b, l, b - len, pt)
        canvas.drawLine(rr, b, rr - len, b, pt)
        canvas.drawLine(rr, b, rr, b - len, pt)
    }

    /** Three small pixel squares walking inwards from each corner (Pixel Grid cards). */
    fun cornerDots(canvas: Canvas, r: RectF, color: Int, size: Float, gap: Float, inset: Float) {
        val step = size + gap
        val l = r.left + inset
        val t = r.top + inset
        val rr = r.right - inset - size
        val b = r.bottom - inset - size
        for (i in 0 until 3) {
            val d = i * step
            rectFill(canvas, l + d, t, l + d + size, t + size, color)       // top-left row
            rectFill(canvas, l, t + d, l + size, t + d + size, color)       // top-left column
            rectFill(canvas, rr - d, t, rr - d + size, t + size, color)     // top-right row
            rectFill(canvas, rr, t + d, rr + size, t + d + size, color)     // top-right column
            rectFill(canvas, l + d, b, l + d + size, b + size, color)       // bottom-left row
            rectFill(canvas, l, b - d, l + size, b - d + size, color)       // bottom-left column
            rectFill(canvas, rr - d, b, rr - d + size, b + size, color)     // bottom-right row
            rectFill(canvas, rr, b - d, rr + size, b - d + size, color)     // bottom-right column
        }
    }

    /** Single accent dot tucked into a chosen card corner. */
    fun cornerAccent(canvas: Canvas, r: RectF, color: Int, radius: Float, inset: Float, right: Boolean = true, bottom: Boolean = false) {
        val cx = if (right) r.right - inset - radius else r.left + inset + radius
        val cy = if (bottom) r.bottom - inset - radius else r.top + inset + radius
        dot(canvas, cx, cy, radius, color)
    }

    /** Small slotted screws around a bezel (Cockpit). */
    fun screws(canvas: Canvas, r: RectF, inset: Float, radius: Float, light: Int, dark: Int) {
        val pts = arrayOf(
            r.left + inset to r.top + inset,
            r.right - inset to r.top + inset,
            r.left + inset to r.bottom - inset,
            r.right - inset to r.bottom - inset,
        )
        for ((x, y) in pts) {
            dot(canvas, x, y, radius, light)
            canvas.drawCircle(x, y, radius, stroke(dark, radius * 0.55f))
            line(canvas, x - radius * 0.7f, y - radius * 0.7f, x + radius * 0.7f, y + radius * 0.7f, dark, radius * 0.55f)
        }
    }

    /** Two rivets on the capsule's horizontal axis (Cockpit cards). */
    fun endRivets(canvas: Canvas, r: RectF, inset: Float, radius: Float, light: Int, dark: Int) {
        val cy = r.centerY()
        for (x in floatArrayOf(r.left + inset, r.right - inset)) {
            dot(canvas, x, cy, radius, light)
            canvas.drawCircle(x, cy, radius, stroke(dark, radius * 0.5f))
        }
    }

    /**
     * Diagonal hazard band clipped to [clip]. Bands are drawn at the top, bottom,
     * left and/or right edges with alternating [colorA]/[colorB] stripes.
     */
    fun hazardBands(
        canvas: Canvas,
        clip: Path,
        r: RectF,
        colorA: Int,
        colorB: Int,
        stripe: Float,
        top: Float = 0f,
        bottom: Float = 0f,
        left: Float = 0f,
        right: Float = 0f,
        alpha: Float = 1f,
    ) {
        if (top <= 0f && bottom <= 0f && left <= 0f && right <= 0f) return
        canvas.save()
        canvas.clipPath(clip)
        val step = stripe * 2f
        fun stripes(rect: RectF, horizontal: Boolean) {
            if (rect.width() <= 0f || rect.height() <= 0f) return
            canvas.save()
            canvas.clipRect(rect)
            rectFill(canvas, rect.left, rect.top, rect.right, rect.bottom, a(colorA, alpha))
            val h = r.height()
            var x = r.left - h - step
            while (x < r.right + h) {
                val path = Path()
                path.moveTo(x, r.bottom)
                path.lineTo(x + stripe, r.bottom)
                path.lineTo(x + stripe + h, r.top)
                path.lineTo(x + h, r.top)
                path.close()
                canvas.drawPath(path, fill(a(colorB, alpha)))
                x += step
            }
            canvas.restore()
        }
        if (top > 0f) stripes(RectF(r.left, r.top, r.right, r.top + top), true)
        if (bottom > 0f) stripes(RectF(r.left, r.bottom - bottom, r.right, r.bottom), true)
        if (left > 0f) stripes(RectF(r.left, r.top, r.left + left, r.bottom), false)
        if (right > 0f) stripes(RectF(r.right - right, r.top, r.right, r.bottom), false)
        canvas.restore()
    }

    /** Diagonal stripes across the whole shape (Tactical/Cockpit/Synthwave buttons). */
    fun diagonalStripes(canvas: Canvas, clip: Path, r: RectF, color: Int, stripe: Float, alpha: Float = 1f) {
        canvas.save()
        canvas.clipPath(clip)
        val step = stripe * 2f
        val h = r.height()
        var x = r.left - h - step
        while (x < r.right + h) {
            val path = Path()
            path.moveTo(x, r.bottom)
            path.lineTo(x + stripe, r.bottom)
            path.lineTo(x + stripe + h, r.top)
            path.lineTo(x + h, r.top)
            path.close()
            canvas.drawPath(path, fill(a(color, alpha)))
            x += step
        }
        canvas.restore()
    }

    /** Parallel diagonal stripes clipped to one rectangle (corner hazard marks, header bands). */
    fun hazardRect(canvas: Canvas, rect: RectF, colorA: Int, colorB: Int, stripe: Float, alpha: Float = 1f) {
        if (rect.width() <= 0f || rect.height() <= 0f) return
        canvas.save()
        canvas.clipRect(rect)
        rectFill(canvas, rect.left, rect.top, rect.right, rect.bottom, a(colorA, alpha))
        val step = stripe * 2f
        val h = rect.height()
        var x = rect.left - h - step
        while (x < rect.right + h) {
            val path = Path()
            path.moveTo(x, rect.bottom)
            path.lineTo(x + stripe, rect.bottom)
            path.lineTo(x + stripe + h, rect.top)
            path.lineTo(x + h, rect.top)
            path.close()
            canvas.drawPath(path, fill(a(colorB, alpha)))
            x += step
        }
        canvas.restore()
    }

    /** Glowing frame: wide low-alpha strokes under a crisp stroke. */
    fun glowRound(canvas: Canvas, r: RectF, radius: Float, color: Int, width: Float, glow: Float) {
        rrStroke(canvas, r, radius, a(color, 0.16f), width + glow * 2f)
        rrStroke(canvas, r, radius, a(color, 0.32f), width + glow)
        rrStroke(canvas, r, radius, color, width)
    }

    fun glowPath(canvas: Canvas, path: Path, color: Int, width: Float, glow: Float) {
        pathStroke(canvas, path, a(color, 0.16f), width + glow * 2f)
        pathStroke(canvas, path, a(color, 0.32f), width + glow)
        pathStroke(canvas, path, color, width)
    }

    fun glowLine(canvas: Canvas, x1: Float, y1: Float, x2: Float, y2: Float, color: Int, width: Float, glow: Float) {
        line(canvas, x1, y1, x2, y2, a(color, 0.20f), width + glow * 2f)
        line(canvas, x1, y1, x2, y2, a(color, 0.40f), width + glow)
        line(canvas, x1, y1, x2, y2, color, width)
    }

    /** Classic Windows 95 3D bevel (1px outer + 1px inner layer). */
    fun bevel(
        canvas: Canvas,
        r: RectF,
        raised: Boolean,
        fillColor: Int,
        u: Float,
        light: Int = 0xFFFFFFFF.toInt(),
        shadow: Int = 0xFF808080.toInt(),
        dark: Int = 0xFF000000.toInt(),
    ) {
        canvas.drawRect(r, fill(fillColor))
        val w = u.coerceAtLeast(1f)
        val outerTL = if (raised) light else dark
        val outerBR = if (raised) dark else light
        val innerTL = if (raised) 0xFFDFDFDF.toInt() else shadow
        val innerBR = if (raised) shadow else 0xFFDFDFDF.toInt()
        var i = r
        for (layer in 0 until 2) {
            val tl = if (layer == 0) outerTL else innerTL
            val br = if (layer == 0) outerBR else innerBR
            rectFill(canvas, i.left, i.top, i.right, i.top + w, tl)
            rectFill(canvas, i.left, i.top, i.left + w, i.bottom, tl)
            rectFill(canvas, i.left, i.bottom - w, i.right, i.bottom, br)
            rectFill(canvas, i.right - w, i.top, i.right, i.bottom, br)
            val n = RectF(i.left + w, i.top + w, i.right - w, i.bottom - w)
            if (n.width() <= 0f || n.height() <= 0f) return
            i = n
        }
    }

    /** Etched 1px border (Win95 group boxes): grey line plus white highlight. */
    fun etched(canvas: Canvas, r: RectF, u: Float, lineColor: Int = 0xFF808080.toInt()) {
        val w = u.coerceAtLeast(1f)
        canvas.drawRect(r, stroke(lineColor, w))
        val i = inset(r, w)
        if (i.width() > 0f && i.height() > 0f) {
            canvas.drawRect(RectF(i.left + w, i.top + w, i.right, i.bottom), stroke(0xFFFFFFFF.toInt(), w))
            canvas.drawRect(RectF(i.left, i.top, i.right - w, i.bottom - w), stroke(0xFFFFFFFF.toInt(), w))
        }
    }

    // ---------------------------------------------------------------- resolver

    data class Spec(
        val role: String,
        val kind: String,
        val fill: Int,
        val border: Int,
        val accent: Int,
        val accentDim: Int,
        val accentStroke: Int,
        val accentBright: Int,
        val tone: String,
        val radius: Float,
        val sw: Float,
        val strong: Boolean = false,
    )

    private fun spec(
        role: String, kind: String, fill: Int, border: Int, accent: Int, accentDim: Int,
        accentStroke: Int, accentBright: Int, tone: String, radius: Float, sw: Float, strong: Boolean = false,
    ) = Spec(role, kind, fill, border, accent, accentDim, accentStroke, accentBright, tone, radius, sw, strong)

    fun resolve(tk: ThemeTokens, role: String, focused: Boolean): Spec {
        val p = tk.c("primary")
        val pd = tk.c("primary_dim")
        val ps = tk.c("primary_stroke")
        val cy = tk.c("cyan")
        val cyd = tk.c("cyan_dim")
        val cys = tk.c("cyan_stroke")
        val em = tk.c("emerald_bright")
        val emd = tk.c("emerald_dim")
        val ems = tk.c("emerald_stroke")
        val wa = tk.c("warning")
        val wad = tk.c("warning_dim")
        val was = tk.c("warning_stroke")
        val da = tk.c("danger")
        val dad = tk.c("danger_dim")
        val das = tk.c("danger_stroke")
        val ds = tk.c("danger_solid")
        val sv = tk.c("surface_variant")
        val st = tk.c("stroke")
        val sf = tk.c("surface")
        val sub = tk.c("subbox_bg")
        val rc = tk.px(tk.d("radius_card"))
        val rcs = tk.px(tk.d("radius_card_soft"))
        val rb = tk.px(tk.d("radius_button"))
        val rbs = tk.px(tk.d("radius_button_sm"))
        val ri = tk.px(tk.d("radius_input"))
        val rch = tk.px(tk.d("radius_chip"))
        val rd = tk.px(tk.d("radius_dialog"))
        val rsh = tk.px(tk.d("radius_sheet"))
        val rk = tk.px(tk.d("radius_key"))
        val rlo = tk.px(tk.d("radius_logo"))
        val rci = tk.px(tk.d("radius_circle"))
        val rsc = tk.px(tk.d("radius_screen"))
        val rte = tk.px(tk.d("radius_terminal"))
        val sc = tk.px(tk.d("stroke_card"))
        val si = tk.px(tk.d("stroke_input"))
        val sfo = tk.px(tk.d("stroke_focus"))
        val sch = tk.px(tk.d("stroke_chip"))
        val sb = tk.px(tk.d("stroke_button"))

        return when (role) {
            "card" -> spec(role, "card", sf, st, p, pd, ps, p, "primary", rc, sc)
            "card_amber" -> spec(role, "card", sf, st, wa, wad, was, wa, "warning", rc, sc)
            "card_soft" -> spec(role, "card", sub, st, p, pd, ps, p, "primary", rcs, sch)
            "dialog" -> spec(role, "card", sf, st, p, pd, ps, p, "primary", rd, sc)
            "sheet" -> spec(role, "sheet", sf, st, p, pd, ps, p, "primary", rsh, sc)
            "screen" -> spec(role, "screen", tk.c("bg_deep"), st, p, pd, ps, p, "primary", rsc, sc)
            "terminal" -> spec(role, "screen", tk.c("bg_deep"), st, p, pd, ps, p, "primary", rte, sc)
            "pill" -> spec(role, "pill", sf, st, p, pd, ps, p, "primary", 1000f, sch)
            "logo" -> spec(role, "logo", p, p, cy, pd, ps, cy, "primary", rlo, sc)
            "nav_indicator" -> spec(role, "nav_indicator", p, p, p, pd, ps, p, "primary", tk.px(tk.d("radius_nav_indicator")), 0f)
            "nav_active" -> spec(role, "nav_active", p, p, p, pd, ps, p, "primary", rc, sc)
            "header" -> spec(role, "header", tk.c("header_bg"), st, p, pd, ps, p, "primary", 0f, sc)
            "bottom_nav" -> spec(role, "bottom_nav", tk.c("nav_bg"), st, p, pd, ps, p, "primary", 0f, sc)
            "input" -> spec(role, "input", tk.c("input_bg"), if (focused) p else st, p, pd, ps, p, "primary", ri, if (focused) sfo else si)
            "chip" -> spec(role, "chip", sv, st, p, pd, ps, p, "neutral", rch, sch)
            "chip_selected" -> spec(role, "chip_tone", pd, ps, p, pd, ps, p, "primary", rch, sch)
            "chip_emerald" -> spec(role, "chip_tone", emd, ems, em, emd, ems, em, "emerald", rch, sch)
            "chip_sky" -> spec(role, "chip_tone", cyd, cys, cy, cyd, cys, cy, "cyan", rch, sch)
            "chip_warning" -> spec(role, "chip_tone", wad, was, wa, wad, was, wa, "warning", rch, sch)
            "chip_danger" -> spec(role, "chip_tone", dad, das, da, dad, das, da, "danger", rch, sch)
            "button_primary" -> spec(role, "primary", p, p, cy, pd, ps, cy, "primary", rb, sb, true)
            "button_surface" -> spec(role, "surface", sv, st, cy, pd, ps, p, "neutral", rb, sb)
            "button_ghost" -> spec(role, "ghost", 0, 0, p, pd, ps, p, "neutral", rb, sb)
            "button_danger" -> spec(role, "danger", ds, da, da, dad, das, ds, "danger", rb, sb, true)
            "button_warning" -> spec(role, "warning", wa, wa, wa, wad, was, wa, "warning", rb, sb, true)
            "button_surface_danger" -> spec(role, "surface_danger", dad, das, da, dad, das, da, "danger", rbs, sb)
            "power_danger" -> spec(role, "power", dad, da, da, dad, das, ds, "danger", rb, sb, true)
            "power_warning" -> spec(role, "power", wad, wa, wa, wad, was, wa, "warning", rb, sb, true)
            "power_sky" -> spec(role, "power", cyd, cy, cy, cyd, cys, cy, "cyan", rb, sb)
            "power_emerald" -> spec(role, "power", emd, em, em, emd, ems, em, "emerald", rb, sb)
            "power_neutral" -> spec(role, "power", sv, st, tk.c("text_secondary"), sv, st, tk.c("text_secondary"), "neutral", rb, sb)
            "key" -> spec(role, "key", sv, st, p, pd, ps, p, "neutral", rk, sb)
            "key_accent" -> spec(role, "key", pd, ps, p, pd, ps, p, "primary", rk, sb)
            "circle_cyan" -> spec(role, "circle", pd, ps, p, pd, ps, p, "primary", rci, sch)
            "circle_green" -> spec(role, "circle", emd, ems, em, emd, ems, em, "emerald", rci, sch)
            "circle_sky" -> spec(role, "circle", cyd, cys, cy, cyd, cys, cy, "cyan", rci, sch)
            "circle_warning" -> spec(role, "circle", wad, was, wa, wad, was, wa, "warning", rci, sch)
            "circle_amber" -> spec(role, "circle", wad, was, wa, wad, was, wa, "warning", rci, sch)
            "circle_danger" -> spec(role, "circle", dad, das, da, dad, das, da, "danger", rci, sch)
            "dot_online" -> spec(role, "dot", em, em, em, emd, ems, em, "emerald", 0f, 0f)
            "dot_idle" -> spec(role, "dot", wa, wa, wa, wad, was, wa, "warning", 0f, 0f)
            "dot_offline" -> spec(role, "dot", da, da, da, dad, das, da, "danger", 0f, 0f)
            else -> spec(role, "card", sf, st, p, pd, ps, p, "primary", rc, sc)
        }
    }

    fun drawFrame(canvas: Canvas, bounds: Rect, role: String, focused: Boolean, tk: ThemeTokens) {
        if (bounds.width() <= 0 || bounds.height() <= 0) return
        val s = resolve(tk, role, focused)
        val r = RectF(bounds)
        if (s.kind == "ghost") return
        when (tk.id) {
            "matrix" -> FramesA.matrix(canvas, r, s, tk)
            "glass" -> FramesA.glass(canvas, r, s, tk)
            "dos" -> FramesA.dos(canvas, r, s, tk)
            "pixel" -> FramesA.pixel(canvas, r, s, tk)
            "tactical" -> FramesB.tactical(canvas, r, s, tk)
            "win95" -> FramesB.win95(canvas, r, s, tk)
            "cockpit" -> FramesB.cockpit(canvas, r, s, tk)
            "synthwave" -> FramesB.synthwave(canvas, r, s, tk)
            "cyber" -> FramesB.cyber(canvas, r, s, tk)
            else -> FramesA.obsidian(canvas, r, s, tk)
        }
    }
}
