package com.pcremote.app

import android.graphics.Canvas
import android.graphics.Path
import android.graphics.RectF
import com.pcremote.app.ThemeDraw as D
import com.pcremote.app.ThemeDraw.Spec
import kotlin.math.min

/** Frame painters: Tactical HUD, Windows 95, Cockpit, Synthwave and Cyberpunk. */
internal object FramesB {

    // ---------------------------------------------------------- Tactical HUD
    fun tactical(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        val cy = tk.c("primary")
        val cut = 8f * u
        fun shape(rect: RectF, radius: Float): Path =
            if (radius >= rect.height() / 2f - 0.01f) Path().apply { addRoundRect(rect, radius, radius, Path.Direction.CW) }
            else D.chamfer(rect, cut, tl = true, tr = false, br = true, bl = false)

        when (s.kind) {
            "card", "sheet", "screen" -> {
                val amber = s.role == "card_amber"
                val tone = if (amber) tk.c("warning") else cy
                val p = if (s.kind == "sheet") D.topRoundedPath(r, s.radius)
                else if (s.kind == "screen") Path().apply { addRoundRect(r, min(s.radius, 16f * u), min(s.radius, 16f * u), Path.Direction.CW) }
                else D.chamfer(r, cut, tl = true, tr = false, br = true, bl = false)
                if (s.role == "card_soft") {
                    D.pathFill(c, p, s.fill)
                    D.pathStroke(c, p, D.a(tk.c("cyan_stroke"), 0.9f), s.sw)
                } else {
                    D.glowPath(c, p, D.a(tone, if (amber) 0.5f else 0.32f), s.sw, 3f * u)
                    D.pathFill(c, p, if (amber) mixColors(s.fill, tk.c("warning_dim"), 0.35f) else s.fill)
                    D.pathStroke(c, p, tone, s.sw)
                    D.cornerBrackets(c, r, D.a(tone, 0.9f), 10f * u, 1.6f * u, 4f * u)
                    if (!amber) {
                        D.line(c, r.left + 14f * u, r.top + 8f * u, r.left + 44f * u, r.top + 8f * u, D.a(tone, 0.7f), 1.5f * u)
                    }
                }
            }
            "chip", "pill", "chip_tone", "input" -> {
                val rad = min(s.radius, r.height() / 2f)
                val tone = if (s.kind == "chip_tone") s.accent else if (s.role == "input" && s.border == cy) cy else s.border
                if (s.role == "input" && s.border == cy) D.glowRound(c, r, rad, D.a(cy, 0.35f), s.sw, 2.4f * u)
                D.rrFill(c, r, rad, s.fill)
                D.rrStroke(c, r, rad, tone, s.sw)
                if (s.role == "chip_selected") {
                    D.cornerBrackets(c, r, s.accent, 5f * u, 1.2f * u, 1.5f * u)
                }
            }
            "primary" -> {
                val path = D.chamfer(r, cut, tl = true, tr = false, br = true, bl = false)
                D.glowPath(c, path, D.a(cy, 0.35f), 0.1f, 3f * u)
                D.pathGradient(c, path, r, intArrayOf(D.brighten(cy, 0.15f), D.darken(cy, 0.15f)))
                D.diagonalStripes(c, path, r, D.a(tk.c("white"), 0.16f), 4f * u)
                D.pathStroke(c, path, D.brighten(cy, 0.35f), 1.2f * u)
            }
            "surface", "key" -> {
                val path = if (s.kind == "key") D.chamfer(r, 4f * u, tl = true, tr = false, br = true, bl = false)
                else D.chamfer(r, cut, tl = true, tr = false, br = true, bl = false)
                D.pathFill(c, path, s.fill)
                D.pathStroke(c, path, D.a(tk.c("cyan_stroke"), 0.95f), s.sw)
            }
            "danger", "warning", "surface_danger" -> {
                val tone = when (s.kind) { "danger" -> tk.c("danger"); "warning" -> tk.c("warning"); else -> tk.c("danger") }
                val path = D.chamfer(r, cut)
                val base = when (s.kind) {
                    "danger" -> tk.c("danger_solid")
                    "warning" -> tk.c("warning")
                    else -> tk.c("danger_dim")
                }
                D.glowPath(c, path, D.a(tone, 0.35f), 0.1f, 2.6f * u)
                D.pathFill(c, path, base)
                D.diagonalStripes(c, path, r, D.a(if (s.kind == "warning") 0xFF000000.toInt() else tk.c("white"), 0.18f), 5f * u)
                D.pathStroke(c, path, D.brighten(tone, 0.3f), s.sw)
            }
            "power" -> {
                val tone = when (tone(s)) {
                    "danger" -> tk.c("danger")
                    "warning" -> tk.c("warning")
                    "cyan" -> cy
                    else -> tk.c("text_secondary")
                }
                val path = D.chamfer(r, cut)
                val base = when (tone(s)) {
                    "danger" -> tk.c("danger_solid")
                    "warning" -> tk.c("warning")
                    "cyan" -> tk.c("primary_dim")
                    else -> s.fill
                }
                if (tone(s) != "neutral") D.glowPath(c, path, D.a(tone, 0.4f), 0.1f, 3f * u)
                D.pathFill(c, path, base)
                if (tone(s) == "danger" || tone(s) == "warning") {
                    D.diagonalStripes(c, path, r, D.a(0xFF000000.toInt(), 0.20f), 5f * u)
                }
                D.pathStroke(c, path, if (tone(s) == "neutral") s.border else D.brighten(tone, 0.25f), if (tone(s) == "neutral") 1.2f * u else 1.6f * u)
                D.cornerBrackets(c, r, D.a(tone, 0.75f), 7f * u, 1.3f * u, 2.5f * u)
            }
            "circle" -> {
                val path = D.chamfer(r, 5f * u, tl = true, tr = false, br = true, bl = false)
                D.pathFill(c, path, s.fill)
                D.pathStroke(c, path, s.accentStroke, s.sw)
                D.rectFill(c, r.left, r.top, r.left + 8f * u, r.top + 1.5f * u, s.accent)
            }
            "logo" -> {
                val path = D.chamfer(r, 7f * u, tl = true, tr = false, br = true, bl = false)
                D.glowPath(c, path, D.a(cy, 0.45f), 0.1f, 3.5f * u)
                D.pathGradient(c, path, r, intArrayOf(D.brighten(cy, 0.2f), D.darken(cy, 0.25f)))
                D.pathStroke(c, path, D.brighten(cy, 0.4f), 1.4f * u)
            }
            "nav_indicator" -> D.rrFill(c, r, s.radius, tk.c("emerald_bright"))
            "nav_active" -> {
                D.rectFill(c, r.left + 10f * u, r.bottom - 3f * u, r.right - 10f * u, r.bottom, tk.c("emerald_bright"))
            }
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.bottom - 1.5f * u, r.right, r.bottom, D.a(cy, 0.55f))
                D.rectFill(c, r.left, r.bottom - 3f * u, r.left + 60f * u, r.bottom, cy)
            }
            "bottom_nav" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.top, r.right, r.top + 1.2f * u, D.a(cy, 0.45f))
            }
            "dot" -> {
                val rad = min(r.width(), r.height()) / 2f
                if (tone(s) != "neutral") D.dot(c, r.centerX(), r.centerY(), rad + 3f * u, D.a(s.accentBright, 0.25f))
                D.dot(c, r.centerX(), r.centerY(), rad, s.accentBright)
            }
        }
    }

    private fun tone(s: Spec): String = s.tone

    // ------------------------------------------------------------- Windows 95
    fun win95(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        val face = tk.c("surface")
        val white = 0xFFFFFFFF.toInt()
        val shadow = 0xFF808080.toInt()
        val black = 0xFF000000.toInt()
        when (s.kind) {
            "card" -> {
                when (s.role) {
                    "dialog" -> D.bevel(c, r, raised = true, fillColor = face, u = u, light = white, shadow = shadow, dark = black)
                    "card_soft" -> D.bevel(c, r, raised = false, fillColor = tk.c("input_bg"), u = u, light = white, shadow = shadow, dark = black)
                    else -> {
                        D.rectFill(c, r.left, r.top, r.right, r.bottom, tk.c("bg"))
                        // Classic etched group box (1px grey with white highlight).
                        val w = u.coerceAtLeast(1f)
                        c.drawRect(r, D.stroke(shadow, w))
                        D.rectFill(c, r.left + w, r.top + w, r.right - w, r.top + 2f * w, white)
                        D.rectFill(c, r.left + w, r.top + w, r.left + 2f * w, r.bottom - w, white)
                    }
                }
            }
            "sheet", "dialog" -> D.bevel(c, r, raised = true, fillColor = face, u = u, light = white, shadow = shadow, dark = black)
            "screen", "terminal" -> {
                D.bevel(c, r, raised = false, fillColor = if (s.kind == "terminal") 0xFF000000.toInt() else face, u = u, light = white, shadow = shadow, dark = black)
            }
            "chip", "pill", "chip_tone" -> {
                if (s.kind == "chip_tone" || s.role == "chip_selected") {
                    D.bevel(c, r, raised = false, fillColor = tk.c("input_bg"), u = u, light = white, shadow = shadow, dark = black)
                    if (s.kind == "chip_tone") c.drawRect(D.inset(r, 2f * u), D.stroke(s.accent, 1f * u))
                } else {
                    D.bevel(c, r, raised = true, fillColor = face, u = u, light = white, shadow = shadow, dark = black)
                }
            }
            "input" -> D.bevel(c, r, raised = false, fillColor = tk.c("input_bg"), u = u, light = white, shadow = shadow, dark = black)
            "primary" -> D.bevel(c, r, raised = true, fillColor = tk.c("primary"), u = u, light = white, shadow = shadow, dark = black)
            "surface", "key" -> D.bevel(c, r, raised = true, fillColor = face, u = u, light = white, shadow = shadow, dark = black)
            "danger" -> D.bevel(c, r, raised = true, fillColor = 0xFF800000.toInt(), u = u, light = white, shadow = shadow, dark = black)
            "warning" -> D.bevel(c, r, raised = true, fillColor = 0xFF808000.toInt(), u = u, light = white, shadow = shadow, dark = black)
            "surface_danger" -> D.bevel(c, r, raised = true, fillColor = face, u = u, light = white, shadow = shadow, dark = black)
            "power" -> D.bevel(c, r, raised = true, fillColor = face, u = u, light = white, shadow = shadow, dark = black)
            "circle" -> D.bevel(c, r, raised = true, fillColor = face, u = u, light = white, shadow = shadow, dark = black)
            "logo" -> D.bevel(c, r, raised = true, fillColor = tk.c("primary"), u = u, light = white, shadow = shadow, dark = black)
            "nav_indicator" -> Unit
            "nav_active" -> D.bevel(c, r, raised = false, fillColor = face, u = u, light = white, shadow = shadow, dark = black)
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, face)
                D.rectFill(c, r.left, r.bottom - u, r.right, r.bottom, shadow)
                D.rectFill(c, r.left, r.bottom - 2f * u, r.right, r.bottom - u, white)
            }
            "bottom_nav" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, face)
                D.rectFill(c, r.left, r.top, r.right, r.top + u, white)
                D.rectFill(c, r.left, r.top + u, r.right, r.top + 2f * u, shadow)
            }
            "dot" -> {
                val rad = min(r.width(), r.height()) / 2f
                D.dot(c, r.centerX(), r.centerY(), rad, s.accentBright)
                c.drawCircle(r.centerX(), r.centerY(), rad, D.stroke(shadow, 1f * u))
            }
        }
    }

    // ---------------------------------------------------------------- Cockpit
    fun cockpit(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        val steel = mixColors(tk.c("surface_variant"), 0xFFFFFFFF.toInt(), 0.14f)
        val steelDark = D.darken(tk.c("surface"), 0.35f)
        val metal = intArrayOf(steel, tk.c("surface"), steelDark)
        val amber = s.role == "card_amber"
        val tone = if (amber) tk.c("warning") else tk.c("primary")
        when (s.kind) {
            "card" -> {
                if (s.role == "card_soft") {
                    D.rrFill(c, r, min(s.radius, 10f * u), D.darken(tk.c("subbox_bg"), 0.1f))
                    D.rrStroke(c, r, min(s.radius, 10f * u), D.a(tk.c("stroke"), 0.9f), 1f * u)
                } else {
                    val rad = min(s.radius, r.height() / 2f)
                    val outline = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                    if (amber) D.glowPath(c, outline, D.a(tone, 0.45f), s.sw, 3f * u)
                    D.rrGradient(c, r, rad, if (amber) intArrayOf(mixColors(steel, tk.c("warning"), 0.18f), mixColors(tk.c("surface"), tk.c("warning_dim"), 0.3f), steelDark) else metal)
                    D.rrStroke(c, r, rad, if (amber) mixColors(tk.c("warning"), tk.c("stroke"), 0.35f) else tk.c("stroke"), s.sw)
                    // inner metallic highlight
                    D.rrStroke(c, D.inset(r, 2.5f * u), rad - 2.5f * u, D.a(tk.c("white"), 0.10f), 1f * u)
                    if (r.width() > 60f * u) {
                        D.screws(c, r, 11f * u, 2.4f * u, steel, steelDark)
                    }
                }
            }
            "sheet", "dialog" -> {
                val rad = s.radius
                D.rrGradient(c, r, rad, metal)
                D.rrStroke(c, r, rad, tk.c("stroke"), s.sw)
                D.rrStroke(c, D.inset(r, 2.5f * u), rad - 2.5f * u, D.a(tk.c("white"), 0.10f), 1f * u)
            }
            "screen", "terminal" -> {
                val rad = min(s.radius, 14f * u)
                D.rrGradient(c, r, rad, metal)
                D.rrStroke(c, r, rad, tk.c("stroke"), 2f * u)
                D.rrFill(c, D.inset(r, 4f * u), rad - 4f * u, if (s.kind == "terminal") 0xFF05080A.toInt() else D.darken(s.fill, 0.25f))
            }
            "chip", "pill", "chip_tone", "input" -> {
                val rad = r.height() / 2f
                val path = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                if (s.role == "input" && s.border == tk.c("primary")) D.glowPath(c, path, D.a(tk.c("primary"), 0.35f), s.sw, 2.4f * u)
                D.rrGradient(c, r, rad, if (s.kind == "chip_tone") intArrayOf(mixColors(steel, s.accent, 0.22f), D.darken(s.fill, 0.15f)) else intArrayOf(mixColors(steel, tk.c("surface"), 0.4f), D.darken(tk.c("input_bg"), 0.05f)))
                D.rrStroke(c, r, rad, if (s.kind == "chip_tone") D.a(s.accent, 0.75f) else if (s.role == "input" && s.border == tk.c("primary")) tk.c("primary") else tk.c("stroke"), s.sw)
            }
            "primary" -> {
                val rad = min(s.radius, r.height() / 2f).coerceAtLeast(4f * u)
                val path = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, path, D.a(tone, 0.35f), 0.1f, 3f * u)
                D.rrGradient(c, r, rad, intArrayOf(D.brighten(tk.c("cyan"), 0.25f), tk.c("cyan"), D.darken(tk.c("cyan"), 0.3f)))
                D.rrStroke(c, D.inset(r, 1f * u), rad, D.a(tk.c("white"), 0.28f), 1f * u)
            }
            "surface", "key" -> {
                val rad = min(s.radius, r.height() / 2f).coerceAtLeast(4f * u)
                // Brushed-metal pill with fine horizontal grain lines.
                D.rrGradient(c, r, rad, metal)
                c.save()
                c.clipPath(Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) })
                var y = r.top + 3f * u
                while (y < r.bottom) {
                    D.line(c, r.left, y, r.right, y, D.a(tk.c("white"), 0.035f), 1f * u)
                    y += 3f * u
                }
                c.restore()
                D.rrStroke(c, r, rad, tk.c("stroke"), s.sw)
                D.rrStroke(c, D.inset(r, 2f * u), rad - 2f * u, D.a(tk.c("white"), 0.08f), 1f * u)
            }
            "danger", "warning", "surface_danger" -> {
                val rad = min(s.radius, r.height() / 2f).coerceAtLeast(4f * u)
                val base = when (s.kind) { "danger" -> tk.c("danger_solid"); "warning" -> tk.c("warning"); else -> tk.c("danger_dim") }
                val outline = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, outline, D.a(base, 0.4f), 0.1f, 3f * u)
                D.rrGradient(c, r, rad, intArrayOf(D.brighten(base, 0.22f), base, D.darken(base, 0.28f)))
                if (s.kind != "surface_danger") {
                    D.hazardBands(c, outline, r, base, 0xFF111111.toInt(), 4f * u, left = 6f * u, right = 6f * u, alpha = 0.55f)
                }
                D.rrStroke(c, r, rad, D.brighten(base, 0.35f), s.sw)
            }
            "power" -> {
                val rad = min(s.radius, r.height() / 2f).coerceAtLeast(4f * u)
                val base = when (s.tone) {
                    "danger" -> tk.c("danger_solid")
                    "warning" -> tk.c("warning")
                    "cyan", "emerald" -> tk.c("cyan")
                    else -> tk.c("surface_variant")
                }
                val outline = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                if (s.tone != "neutral") D.glowPath(c, outline, D.a(base, 0.42f), 0.1f, 3f * u)
                D.rrGradient(c, r, rad, intArrayOf(D.brighten(base, 0.25f), base, D.darken(base, 0.35f)))
                val stripes = when (s.tone) {
                    "danger" -> 0xFF111111.toInt()
                    "warning" -> 0xFF3A2500.toInt()
                    else -> 0xFFFFFFFF.toInt()
                }
                if (s.tone == "danger" || s.tone == "warning") {
                    D.hazardBands(c, outline, r, base, stripes, 4.5f * u, left = 7f * u, right = 7f * u, alpha = 0.5f)
                } else if (s.tone == "cyan" || s.tone == "emerald") {
                    D.diagonalStripes(c, outline, r, D.a(tk.c("white"), 0.10f), 6f * u)
                }
                D.rrStroke(c, r, rad, if (s.tone == "neutral") tk.c("stroke") else D.brighten(base, 0.4f), s.sw)
                D.rrStroke(c, D.inset(r, 2f * u), rad - 2f * u, D.a(tk.c("white"), 0.12f), 1f * u)
            }
            "circle" -> {
                val rad = min(s.radius, r.height() / 2f)
                val outline = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, outline, D.a(s.accent, 0.30f), s.sw, 2f * u)
                D.rrGradient(c, r, rad, intArrayOf(mixColors(steel, s.accent, 0.22f), D.darken(s.fill, 0.2f)))
                D.rrStroke(c, r, rad, D.a(s.accent, 0.7f), s.sw)
            }
            "logo" -> {
                val rad = min(s.radius, r.height() / 2f).coerceAtLeast(4f * u)
                val outline = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, outline, D.a(tone, 0.45f), 0.1f, 4f * u)
                D.rrGradient(c, r, rad, intArrayOf(D.brighten(tk.c("primary"), 0.25f), tk.c("primary"), D.darken(tk.c("primary"), 0.4f)))
                D.rrStroke(c, r, rad, tk.c("stroke"), 2f * u)
                D.rrStroke(c, D.inset(r, 3f * u), rad - 3f * u, D.a(tk.c("white"), 0.25f), 1f * u)
            }
            "nav_indicator" -> D.rrFill(c, r, 1f * u, tk.c("danger"))
            "nav_active" -> D.rectFill(c, r.left + 8f * u, r.bottom - 2.5f * u, r.right - 8f * u, r.bottom, tk.c("danger"))
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.bottom - u, r.right, r.bottom, tk.c("stroke"))
                D.rectFill(c, r.left, r.top, r.right, r.top + u, D.a(tk.c("white"), 0.08f))
            }
            "bottom_nav" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.top, r.right, r.top + 2f * u, tk.c("stroke"))
                D.rectFill(c, r.left, r.top + 2f * u, r.right, r.top + 3f * u, D.a(tk.c("white"), 0.08f))
            }
            "dot" -> {
                val rad = min(r.width(), r.height()) / 2f
                if (s.tone != "neutral") D.dot(c, r.centerX(), r.centerY(), rad + 3f * u, D.a(s.accentBright, 0.28f))
                D.dot(c, r.centerX(), r.centerY(), rad, s.accentBright)
            }
        }
    }

    // -------------------------------------------------------------- Synthwave
    fun synthwave(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        val pink = tk.c("primary")
        val cy = tk.c("cyan")
        val amber = tk.c("warning")
        val violet = tk.c("surface_variant")
        val white = tk.c("white")
        when (s.kind) {
            "card", "sheet", "screen" -> {
                val rad = if (s.kind == "sheet") 0f else min(s.radius, r.height() / 2f)
                val outline = if (s.kind == "sheet") D.topRoundedPath(r, s.radius) else Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                val gradient = when {
                    s.role == "card_amber" -> intArrayOf(pink, amber)
                    s.role == "card_soft" -> intArrayOf(D.a(tk.c("primary"), 0.55f), D.a(cy, 0.55f))
                    else -> intArrayOf(pink, cy)
                }
                if (s.role != "card_soft") {
                    D.glowPath(c, outline, D.a(pink, 0.22f), s.sw, 3f * u)
                }
                if (s.kind == "sheet") {
                    D.pathGradient(c, outline, r, intArrayOf(mixColors(violet, pink, 0.10f), tk.c("surface"), tk.c("surface_variant")))
                } else {
                    D.rrGradient(c, r, rad, intArrayOf(mixColors(violet, pink, 0.08f), tk.c("surface"), tk.c("surface_variant")))
                }
                if (s.kind == "sheet") D.pathGradientStroke(c, outline, r, gradient, s.sw + 0.5f * u)
                else D.rrGradientStroke(c, r, rad, gradient, s.sw + 0.5f * u)
                if (s.role == "card" || s.role == "card_amber") {
                    // thin inner glass highlight
                    if (s.kind != "sheet") D.rrStroke(c, D.inset(r, 3f * u), rad - 3f * u, D.a(white, 0.06f), 1f * u)
                }
            }
            "chip", "pill", "chip_tone", "input" -> {
                val rad = min(s.radius, r.height() / 2f)
                val active = (s.role == "input" && s.border == pink) || s.role == "chip_selected"
                val grad = when (s.kind) {
                    "chip_tone" -> intArrayOf(s.accent, D.brighten(s.accent, 0.3f))
                    else -> intArrayOf(pink, cy)
                }
                if (active) D.glowRound(c, r, rad, D.a(pink, 0.35f), s.sw, 2.6f * u)
                D.rrGradient(c, r, rad, intArrayOf(mixColors(tk.c("input_bg"), violet, 0.35f), tk.c("input_bg")))
                D.rrGradientStroke(c, r, rad, grad, if (active) s.sw + 0.6f * u else s.sw)
            }
            "primary" -> neonPill(c, r, s, tk, intArrayOf(pink, amber), pink, 0.75f)
            "danger" -> {
                val rad = min(s.radius, r.height() / 2f)
                val path = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, path, D.a(pink, 0.45f), 0.1f, 3.5f * u)
                D.rrGradient(c, r, rad, intArrayOf(tk.c("danger_solid"), D.darken(tk.c("danger_solid"), 0.18f)))
                D.hazardBands(c, path, r, D.darken(pink, 0.15f), 0xFF1A0620.toInt(), 4.5f * u, left = 7f * u, right = 7f * u, alpha = 0.7f)
                D.rrStroke(c, D.inset(r, 1f * u), rad, D.a(white, 0.35f), 1f * u)
            }
            "warning" -> neonPill(c, r, s, tk, intArrayOf(amber, 0xFFFFD166.toInt()), amber, 0.45f)
            "surface" -> {
                val rad = min(s.radius, r.height() / 2f)
                val outline = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, outline, D.a(violet, 0.5f), 0.1f, 2.4f * u)
                D.rrGradient(c, r, rad, intArrayOf(mixColors(violet, pink, 0.12f), tk.c("surface")))
                D.rrGradientStroke(c, r, rad, intArrayOf(D.a(pink, 0.75f), D.a(cy, 0.75f)), s.sw)
            }
            "surface_danger" -> {
                val rad = min(s.radius, r.height() / 2f)
                D.glowRound(c, r, rad, D.a(pink, 0.30f), s.sw, 2f * u)
                D.rrGradient(c, r, rad, intArrayOf(mixColors(tk.c("surface"), tk.c("danger"), 0.20f), tk.c("surface")))
                D.rrStroke(c, r, rad, D.a(tk.c("danger"), 0.7f), s.sw)
            }
            "power" -> {
                val rad = min(s.radius, r.height() / 2f)
                val colors = when (s.tone) {
                    "danger" -> intArrayOf(tk.c("danger_solid"), D.darken(pink, 0.2f))
                    "warning" -> intArrayOf(amber, 0xFFFFD166.toInt())
                    "cyan" -> intArrayOf(cy, D.darken(cy, 0.3f))
                    "emerald" -> intArrayOf(tk.c("emerald_bright"), tk.c("emerald"))
                    else -> intArrayOf(mixColors(violet, tk.c("primary"), 0.25f), violet)
                }
                val glowTone = when (s.tone) {
                    "danger" -> tk.c("danger_solid")
                    "warning" -> amber
                    "cyan", "emerald" -> cy
                    else -> tk.c("primary")
                }
                val outline = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, outline, D.a(glowTone, 0.42f), 0.1f, 3.4f * u)
                D.rrGradient(c, r, rad, colors)
                if (s.tone == "danger") {
                    D.hazardBands(c, outline, r, tk.c("danger_solid"), 0xFF20061A.toInt(), 4.5f * u, left = 7f * u, right = 7f * u, alpha = 0.65f)
                }
                D.rrStroke(c, D.inset(r, 1.2f * u), rad, D.a(white, 0.32f), 1.1f * u)
            }
            "key" -> {
                D.rrGradient(c, r, min(s.radius, 8f * u), intArrayOf(mixColors(violet, pink, 0.15f), tk.c("surface_variant")))
                D.rrGradientStroke(c, r, min(s.radius, 8f * u), intArrayOf(D.a(pink, 0.6f), D.a(cy, 0.6f)), s.sw)
            }
            "circle" -> {
                val rad = min(s.radius, r.height() / 2f)
                val outline = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, outline, D.a(s.accent, 0.32f), s.sw, 2.2f * u)
                D.rrGradient(c, r, rad, intArrayOf(mixColors(violet, s.accent, 0.25f), tk.c("surface_variant")))
                D.rrGradientStroke(c, r, rad, intArrayOf(s.accent, D.a(pink, 0.8f)), s.sw)
            }
            "logo" -> {
                val rad = min(s.radius, r.height() / 2f).coerceAtLeast(4f * u)
                neonPill(c, r, s, tk, intArrayOf(pink, amber), pink, 1f)
                D.rrStroke(c, D.inset(r, 4f * u), rad - 4f * u, D.a(white, 0.45f), 1.2f * u)
            }
            "nav_indicator" -> {
                D.glowRound(c, r, r.height() / 2f, cy, 0f, 2f * u)
                D.rrFill(c, r, r.height() / 2f, cy)
            }
            "nav_active" -> {
                val y = r.bottom - 4f * u
                D.glowLine(c, r.left + 12f * u, y, r.right - 12f * u, y, cy, 2.2f * u, 3f * u)
            }
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.bottom - 1.5f * u, r.right, r.bottom, D.a(pink, 0.55f))
                D.rectFill(c, r.left, r.bottom - 2.5f * u, r.left + 90f * u, r.bottom, cy)
            }
            "bottom_nav" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.top, r.right, r.top + 1.5f * u, D.a(pink, 0.55f))
            }
            "dot" -> {
                val rad = min(r.width(), r.height()) / 2f
                if (s.tone != "neutral") D.dot(c, r.centerX(), r.centerY(), rad + 3.5f * u, D.a(s.accentBright, 0.28f))
                D.dot(c, r.centerX(), r.centerY(), rad, s.accentBright)
            }
        }
    }

    private fun neonPill(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens, colors: IntArray, glow: Int, alpha: Float) {
        val u = tk.density
        val rad = min(s.radius, r.height() / 2f).coerceAtLeast(4f * u)
        val path = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
        D.glowPath(c, path, D.a(glow, 0.5f * alpha), 0.1f, 3.2f * u)
        D.rrGradient(c, r, rad, colors, vertical = false)
        D.rrStroke(c, D.inset(r, 1.2f * u), rad, D.a(tk.c("white"), 0.35f), 1.1f * u)
    }

    // -------------------------------------------------------------- Cyberpunk
    fun cyber(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        val yellow = tk.c("primary")
        val cy = tk.c("cyan")
        val amber = tk.c("warning")
        val red = tk.c("danger")
        val cut = 10f * u
        val ink = tk.c("on_accent")
        when (s.kind) {
            "card", "sheet", "screen", "dialog" -> {
                val amberCard = s.role == "card_amber"
                val gpuTint = s.role == "card"
                val borderColor = when {
                    amberCard -> amber
                    s.kind == "screen" -> D.a(cy, 0.8f)
                    else -> tk.c("stroke")
                }
                val fillColor = when {
                    amberCard -> mixColors(s.fill, tk.c("warning_dim"), 0.35f)
                    s.role == "card_soft" -> s.fill
                    else -> s.fill
                }
                val p = if (s.kind == "sheet") D.topRoundedPath(r, s.radius)
                else D.chamfer(r, if (s.kind == "card" && s.role == "card_soft") 6f * u else cut, tl = true, tr = false, br = true, bl = false)
                if (amberCard) D.glowPath(c, p, D.a(amber, 0.35f), s.sw, 2.4f * u)
                D.pathFill(c, p, fillColor)
                if (s.role != "card_soft") {
                    // Faint circuit scan-lines inside cards.
                    c.save()
                    c.clipPath(p)
                    var y = r.top + 8f * u
                    while (y < r.bottom) {
                        D.rectFill(c, r.left, y, r.right, y + 1f * u, D.a(tk.c("white"), 0.025f))
                        y += 8f * u
                    }
                    c.restore()
                }
                D.pathStroke(c, p, borderColor, s.sw)
                // Hazard-yellow corner stripe at the top-right (CPU card / GPU cyan tint).
                val corner = RectF(r.right - 34f * u, r.top + 2f * u, r.right - 14f * u, r.top + 6f * u)
                if (s.kind == "card" && s.role == "card") {
                    D.hazardRect(c, corner, yellow, 0xFF0A0C0B.toInt(), 2.2f * u, 0.85f)
                } else if (s.kind == "card" && s.role == "card_amber") {
                    D.hazardRect(c, corner, amber, 0xFF0A0C0B.toInt(), 2.2f * u, 0.85f)
                } else if (s.kind == "screen" || s.kind == "terminal") {
                    D.cornerBrackets(c, r, D.a(cy, 0.85f), 10f * u, 1.6f * u, 4f * u)
                }
                if (gpuTint && s.kind == "dialog") {
                    D.pathStroke(c, p, D.a(cy, 0.5f), 1f * u)
                }
            }
            "chip", "pill", "chip_tone", "input" -> {
                val fp = D.chamfer(r, 4f * u, tl = true, tr = false, br = true, bl = false)
                val active = (s.role == "input" && s.border == yellow) || s.role == "chip_selected"
                if (active) D.glowPath(c, fp, D.a(yellow, 0.3f), s.sw, 2f * u)
                D.pathFill(c, fp, if (s.kind == "chip_tone") mixColors(s.fill, s.accent, 0.16f) else s.fill)
                D.pathStroke(c, fp, when {
                    s.kind == "chip_tone" -> s.accent
                    active -> yellow
                    s.role == "input" && s.border == c_primary(tk) -> cy
                    else -> s.border
                }, s.sw)
            }
            "primary" -> {
                val p = D.chamfer(r, cut, tl = true, tr = false, br = true, bl = false)
                D.glowPath(c, p, D.a(yellow, 0.35f), 0.1f, 2.6f * u)
                D.pathGradient(c, p, r, intArrayOf(D.brighten(yellow, 0.10f), yellow, D.darken(yellow, 0.12f)))
                c.save()
                c.clipPath(p)
                D.rectFill(c, r.left + r.width() * 0.62f, r.top, r.left + r.width() * 0.62f + 3f * u, r.bottom, D.a(ink, 0.25f))
                c.restore()
                D.pathStroke(c, p, D.brighten(yellow, 0.4f), 1.2f * u)
            }
            "surface", "key" -> {
                val p = D.chamfer(r, if (s.kind == "key") 5f * u else cut, tl = true, tr = false, br = true, bl = false)
                D.pathFill(c, p, s.fill)
                D.pathStroke(c, p, if (s.kind == "key") tk.c("stroke") else D.a(cy, 0.45f), s.sw)
                if (s.kind == "surface") {
                    D.pathStroke(c, p, D.a(tk.c("white"), 0.06f), 1f * u)
                }
            }
            "danger" -> {
                val p = D.chamfer(r, cut)
                D.glowPath(c, p, D.a(red, 0.4f), 0.1f, 2.8f * u)
                D.pathGradient(c, p, r, intArrayOf(tk.c("danger_solid"), D.darken(tk.c("danger_solid"), 0.25f)))
                D.hazardBands(c, p, r, tk.c("danger_solid"), 0xFF12050A.toInt(), 4.5f * u, left = 12f * u, right = 12f * u, alpha = 0.75f)
                D.pathStroke(c, p, D.brighten(red, 0.25f), s.sw)
            }
            "warning" -> {
                val p = D.chamfer(r, cut)
                D.glowPath(c, p, D.a(yellow, 0.4f), 0.1f, 2.8f * u)
                D.pathFill(c, p, yellow)
                c.save()
                c.clipPath(p)
                D.rectFill(c, r.left + r.width() * 0.68f, r.top, r.left + r.width() * 0.68f + 4f * u, r.bottom, D.a(ink, 0.25f))
                c.restore()
                D.pathStroke(c, p, D.brighten(yellow, 0.4f), s.sw)
            }
            "surface_danger" -> {
                val p = D.chamfer(r, cut, tl = true, tr = false, br = true, bl = false)
                D.pathFill(c, p, mixColors(tk.c("danger_dim"), tk.c("danger_solid"), 0.18f))
                D.pathStroke(c, p, D.a(red, 0.7f), s.sw)
            }
            "power" -> {
                val p = D.chamfer(r, cut)
                when (s.tone) {
                    "danger" -> {
                        D.glowPath(c, p, D.a(red, 0.45f), 0.1f, 3f * u)
                        D.pathGradient(c, p, r, intArrayOf(tk.c("danger_solid"), D.darken(tk.c("danger_solid"), 0.3f)))
                        D.hazardBands(c, p, r, tk.c("danger_solid"), 0xFF12050A.toInt(), 4.5f * u, left = 11f * u, right = 11f * u, alpha = 0.8f)
                        D.pathStroke(c, p, D.brighten(red, 0.3f), s.sw)
                    }
                    "warning" -> {
                        D.glowPath(c, p, D.a(yellow, 0.4f), 0.1f, 3f * u)
                        D.pathGradient(c, p, r, intArrayOf(D.brighten(yellow, 0.12f), yellow, D.darken(yellow, 0.15f)))
                        c.save(); c.clipPath(p)
                        D.rectFill(c, r.right - 18f * u, r.top, r.right - 13f * u, r.bottom, D.a(ink, 0.22f))
                        c.restore()
                        D.pathStroke(c, p, D.brighten(yellow, 0.45f), s.sw)
                    }
                    "cyan" -> {
                        D.glowPath(c, p, D.a(cy, 0.42f), 0.1f, 3f * u)
                        D.pathFill(c, p, mixColors(tk.c("input_bg"), cy, 0.14f))
                        D.pathStroke(c, p, cy, s.sw)
                        D.cornerBrackets(c, r, D.a(cy, 0.9f), 8f * u, 1.4f * u, 3f * u)
                    }
                    else -> {
                        D.pathGradient(c, p, r, intArrayOf(mixColors(tk.c("surface_variant"), red, 0.22f), tk.c("surface")))
                        D.pathStroke(c, p, D.a(red, 0.55f), s.sw)
                        D.hazardBands(c, p, r, D.a(red, 0.5f), D.a(tk.c("surface"), 0.2f), 4f * u, left = 7f * u, right = 7f * u, alpha = 0.6f)
                    }
                }
            }
            "circle" -> {
                val p = D.chamfer(r, 5f * u, tl = true, tr = false, br = true, bl = false)
                D.pathFill(c, p, s.fill)
                D.pathStroke(c, p, s.accentStroke, s.sw)
                D.rectFill(c, r.left, r.top, r.left + 7f * u, r.top + 1.6f * u, s.accent)
            }
            "logo" -> {
                val p = D.chamfer(r, 7f * u, tl = true, tr = false, br = true, bl = false)
                D.glowPath(c, p, D.a(yellow, 0.4f), 0.1f, 3f * u)
                D.pathGradient(c, p, r, intArrayOf(yellow, D.darken(yellow, 0.2f)))
                D.hazardBands(c, p, r, yellow, 0xFF0A0C0B.toInt(), 4f * u, bottom = 6f * u, alpha = 0.8f)
                D.pathStroke(c, p, D.brighten(yellow, 0.4f), 1.2f * u)
            }
            "nav_indicator" -> D.rectFill(c, r.left, r.top, r.right, r.bottom, yellow)
            "nav_active" -> {
                val p = D.chamfer(r, 5f * u, tl = true, tr = false, br = true, bl = false)
                D.pathFill(c, p, yellow)
            }
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.bottom - 1.5f * u, r.right, r.bottom, D.a(yellow, 0.7f))
                D.rectFill(c, r.left, r.bottom - 3f * u, r.left + 70f * u, r.bottom, yellow)
            }
            "bottom_nav" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.top, r.right, r.top + 1.5f * u, D.a(yellow, 0.6f))
            }
            "dot" -> {
                val rad = min(r.width(), r.height()) / 2f
                if (s.tone != "neutral") D.dot(c, r.centerX(), r.centerY(), rad + 3f * u, D.a(s.accentBright, 0.25f))
                D.dot(c, r.centerX(), r.centerY(), rad, s.accentBright)
            }
        }
    }

    private fun c_primary(tk: ThemeTokens): Int = tk.c("primary")
}
