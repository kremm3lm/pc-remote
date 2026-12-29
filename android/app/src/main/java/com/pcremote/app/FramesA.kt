package com.pcremote.app

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import com.pcremote.app.ThemeDraw as D
import com.pcremote.app.ThemeDraw.Spec
import kotlin.math.min

/** Frame painters: Obsidian, Matrix HUD, Aurora Glass, Retro DOS and Pixel Grid. */
internal object FramesA {

    // ------------------------------------------------------------- Obsidian
    fun obsidian(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        when (s.kind) {
            "card" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.border, s.sw)
            }
            "sheet" -> {
                val path = D.topRoundedPath(r, s.radius)
                D.pathFill(c, path, s.fill)
                D.pathStroke(c, path, s.border, s.sw)
            }
            "screen" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.border, s.sw)
            }
            "pill" -> {
                val rad = r.height() / 2f
                D.rrFill(c, r, rad, s.fill)
                D.rrStroke(c, r, rad, s.border, s.sw)
            }
            "chip", "chip_tone", "input" -> {
                val rad = min(s.radius, r.height() / 2f)
                D.rrFill(c, r, rad, s.fill)
                D.rrStroke(c, r, rad, s.border, s.sw)
            }
            "logo" -> D.rrGradient(c, r, s.radius, intArrayOf(s.fill, s.accent), vertical = false)
            "nav_indicator" -> D.rrFill(c, r, s.radius, s.fill)
            "nav_active" -> Unit
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.bottom - u, r.right, r.bottom, s.border)
            }
            "bottom_nav" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.top, r.right, r.top + u, s.border)
            }
            "primary" -> D.rrGradient(c, r, s.radius, intArrayOf(s.fill, s.accent), vertical = false)
            "surface", "surface_danger", "power", "key" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.border, s.sw)
            }
            "danger", "warning" -> D.rrFill(c, r, s.radius, s.fill)
            "circle" -> {
                if (s.role == "circle_amber") D.dot(c, r.centerX(), r.centerY(), min(r.width(), r.height()) / 2f, s.fill)
                else D.rrFill(c, r, s.radius, s.fill)
                if (s.role != "circle_amber") D.rrStroke(c, r, s.radius, s.border, s.sw)
                else c.drawCircle(r.centerX(), r.centerY(), min(r.width(), r.height()) / 2f, D.stroke(s.border, s.sw))
            }
            "dot" -> {
                val rad = min(r.width(), r.height()) / 2f
                if (s.tone == "emerald") D.dot(c, r.centerX(), r.centerY(), rad + 2f * u, D.a(s.accentBright, 0.25f))
                D.dot(c, r.centerX(), r.centerY(), rad, s.accentBright)
            }
        }
    }

    // ------------------------------------------------------------ Matrix HUD
    fun matrix(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        val p = tk.c("primary")
        when (s.kind) {
            "card" -> {
                val rad = s.radius
                D.rrFill(c, r, rad, s.fill)
                val edge = mixColors(s.border, s.accent, 0.35f)
                D.rrStroke(c, r, rad, edge, s.sw)
                if (s.role == "card_soft") {
                    D.line(c, r.left + 8f * u, r.top + 5f * u, r.left + 20f * u, r.top + 5f * u, D.a(s.accent, 0.55f), 1.5f * u)
                    D.line(c, r.right - 20f * u, r.bottom - 5f * u, r.right - 8f * u, r.bottom - 5f * u, D.a(s.accent, 0.55f), 1.5f * u)
                } else {
                    D.cornerBrackets(c, r, D.a(s.accent, 0.85f), 9f * u, 1.6f * u, 3f * u)
                    // Faint scan ticks along the bottom edge, like the reference HUD cards.
                    var x = r.left + 18f * u
                    while (x < r.right - 18f * u) {
                        D.rectFill(c, x, r.bottom - 6f * u, x + 5f * u, r.bottom - 4f * u, D.a(s.accent, 0.18f))
                        x += 9f * u
                    }
                }
            }
            "sheet" -> {
                D.pathFill(c, D.topRoundedPath(r, s.radius), s.fill)
                D.pathStroke(c, D.topRoundedPath(r, s.radius), s.accent, s.sw)
                D.cornerBrackets(c, r, D.a(s.accent, 0.85f), 9f * u, 1.6f * u, 4f * u)
            }
            "screen" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, mixColors(s.border, tk.c("emerald"), 0.45f), s.sw)
                D.cornerBrackets(c, r, D.a(tk.c("emerald_bright"), 0.7f), 8f * u, 1.5f * u, 3f * u)
            }
            "chip", "pill", "chip_tone" -> {
                val rad = min(s.radius, r.height() / 2f)
                D.rrFill(c, r, rad, s.fill)
                D.rrStroke(c, r, rad, if (s.kind == "chip_tone") s.accentStroke else s.border, s.sw)
                if (s.role == "chip_selected") {
                    D.rectFill(c, r.left + 2f * u, r.top + 3f * u, r.left + 4.5f * u, r.bottom - 3f * u, s.accent)
                }
            }
            "input" -> {
                val rad = s.radius
                D.rrFill(c, r, rad, s.fill)
                D.rrStroke(c, r, rad, if (s.role == "input" && s.border == tk.c("primary")) p else s.border, s.sw)
                // Cursor-style end ticks
                D.rectFill(c, r.left + 3f * u, r.centerY() - 5f * u, r.left + 4.5f * u, r.centerY() + 5f * u, D.a(s.accent, 0.7f))
            }
            "primary" -> {
                val rad = s.radius
                D.rrGradient(c, r, rad, intArrayOf(D.brighten(tk.c("primary"), 0.18f), tk.c("primary"), D.darken(tk.c("primary"), 0.12f)))
                D.rrStroke(c, r, rad, D.brighten(tk.c("primary"), 0.45f), 1.2f * u)
            }
            "surface", "surface_danger", "key" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.border, s.sw)
            }
            "danger" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, D.brighten(s.accent, 0.25f), 1f * u)
            }
            "warning" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, D.brighten(s.accent, 0.25f), 1f * u)
            }
            "power" -> {
                val rad = s.radius
                val path = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                val shadow = D.a(s.accent, 0.16f)
                D.pathFill(c, path, when (s.tone) {
                    "danger" -> D.darken(tk.c("danger_dim"), 0.2f)
                    "warning" -> D.darken(tk.c("warning_dim"), 0.1f)
                    "emerald", "cyan" -> D.darken(tk.c("emerald_dim"), 0.15f)
                    else -> s.fill
                })
                if (s.tone != "neutral") {
                    D.diagonalStripes(c, path, r, D.a(s.accent, 0.45f), 4f * u, 0.55f)
                    D.rectFill(c, r.left, r.top, r.right, r.top + 1f * u, shadow)
                }
                D.pathStroke(c, path, if (s.tone == "neutral") s.border else s.accentBright, if (s.tone == "neutral") 1f * u else 1.6f * u)
                if (s.tone == "danger") {
                    D.hazardBands(c, path, r, tk.c("warning"), 0xFF0A0A0A.toInt(), 3.5f * u, left = 5f * u, right = 5f * u, alpha = 0.95f)
                }
            }
            "circle" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.accentStroke, s.sw)
                D.rectFill(c, r.left, r.top, r.left + 5f * u, r.top + 1.6f * u, s.accent)
            }
            "logo" -> {
                D.rrGradient(c, r, s.radius, intArrayOf(tk.c("primary"), tk.c("emerald")))
                D.cornerBrackets(c, r, D.a(tk.c("on_accent"), 0.55f), 7f * u, 1.5f * u, 4f * u)
            }
            "nav_indicator" -> D.rrFill(c, r, s.radius, s.fill)
            "nav_active" -> D.rectFill(c, r.left + 8f * u, r.bottom - 2.5f * u, r.right - 8f * u, r.bottom, tk.c("primary"))
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.bottom - 1.5f * u, r.right, r.bottom, D.a(tk.c("primary"), 0.55f))
                D.rectFill(c, r.left, r.bottom - 2.5f * u, r.left + 46f * u, r.bottom, tk.c("primary"))
            }
            "bottom_nav" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.top, r.right, r.top + 1.5f * u, D.a(tk.c("primary"), 0.6f))
            }
            "dot" -> {
                val rad = min(r.width(), r.height()) / 2f
                if (s.tone == "emerald") D.dot(c, r.centerX(), r.centerY(), rad + 3f * u, D.a(s.accentBright, 0.22f))
                D.dot(c, r.centerX(), r.centerY(), rad, s.accentBright)
            }
        }
    }

    // ----------------------------------------------------------- Aurora Glass
    fun glass(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        val white = tk.c("white")
        when (s.kind) {
            "card" -> {
                val rad = min(s.radius, r.height() / 2f)
                val tinted = when (s.role) {
                    "card_amber" -> mixColors(s.fill, tk.c("warning"), 0.16f)
                    // Dialogs sit over live content; keep them nearly opaque so text stays readable.
                    "dialog" -> withAlpha(s.fill, 0.97f)
                    else -> s.fill
                }
                val colors = intArrayOf(
                    mixColors(tinted, white, 0.12f),
                    tinted,
                    mixColors(tinted, 0xFF000000.toInt(), 0.16f),
                )
                D.glowRound(c, r, rad, D.a(s.accent, 0.22f), s.sw, 2.4f * u)
                D.rrGradient(c, r, rad, colors)
                D.rrStroke(c, r, rad, D.a(white, 0.20f), s.sw)
                // soft top sheen
                D.rrStroke(c, D.inset(r, 1.5f * u), rad, D.a(white, 0.10f), 1f * u)
            }
            "sheet" -> {
                // Bottom sheet over live content: frosted gradient with an almost opaque base.
                val base = withAlpha(s.fill, 0.97f)
                val colors = intArrayOf(
                    mixColors(base, white, 0.10f),
                    base,
                    mixColors(base, 0xFF000000.toInt(), 0.14f),
                )
                val path = D.topRoundedPath(r, s.radius)
                D.pathGradient(c, path, r, colors)
                D.pathStroke(c, path, D.a(white, 0.26f), s.sw)
                D.pathStroke(c, D.topRoundedPath(D.inset(r, 1.5f * u), s.radius), D.a(white, 0.08f), 1f * u)
            }
            "screen" -> {
                val colors = intArrayOf(D.a(tk.c("bg_deep"), 0.94f), D.a(tk.c("surface"), 0.82f))
                D.glowRound(c, r, s.radius, D.a(s.accent, 0.20f), s.sw, 2f * u)
                D.rrGradient(c, r, s.radius, colors)
                D.rrStroke(c, r, s.radius, D.a(white, 0.18f), s.sw)
            }
            "chip", "chip_tone", "pill", "input" -> {
                val rad = if (s.kind == "input") min(s.radius, r.height() / 2f) else r.height() / 2f
                val tint = if (s.kind == "chip_tone") mixColors(s.fill, s.accent, 0.12f) else s.fill
                if (s.kind == "input" && s.border == tk.c("primary")) {
                    D.glowRound(c, r, rad, D.a(tk.c("primary"), 0.35f), s.sw, 2.2f * u)
                    D.rrFill(c, r, rad, tint)
                    D.rrStroke(c, r, rad, tk.c("primary"), s.sw)
                } else {
                    D.rrGradient(c, r, rad, intArrayOf(mixColors(tint, white, 0.08f), tint))
                    D.rrStroke(c, r, rad, if (s.kind == "chip_tone") D.a(s.accent, 0.55f) else D.a(white, 0.22f), s.sw)
                }
            }
            "primary" -> {
                val rad = r.height() / 2f
                val path = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.glowPath(c, path, D.a(tk.c("primary"), 0.45f), 0.1f, 3f * u)
                D.rrGradient(c, r, rad, intArrayOf(tk.c("primary"), tk.c("cyan")), vertical = false)
                D.rrStroke(c, D.inset(r, 1f * u), rad, D.a(white, 0.35f), 1f * u)
            }
            "surface" -> {
                val rad = r.height() / 2f
                D.rrGradient(c, r, rad, intArrayOf(mixColors(s.fill, white, 0.10f), s.fill))
                D.rrStroke(c, r, rad, D.a(white, 0.22f), s.sw)
            }
            "danger" -> pillGlow(c, r, s, tk, intArrayOf(D.brighten(tk.c("danger_solid"), 0.18f), tk.c("danger_solid")), tk.c("danger"))
            "warning" -> pillGlow(c, r, s, tk, intArrayOf(D.brighten(tk.c("warning"), 0.22f), tk.c("warning")), tk.c("warning"))
            "surface_danger" -> {
                val rad = r.height() / 2f
                D.glowRound(c, r, rad, D.a(tk.c("danger"), 0.35f), s.sw, 2.4f * u)
                D.rrGradient(c, r, rad, intArrayOf(mixColors(s.fill, tk.c("danger"), 0.18f), s.fill))
                D.rrStroke(c, r, rad, D.a(tk.c("danger"), 0.65f), s.sw)
            }
            "power" -> {
                val rad = r.height() / 2f
                val tint = when (s.tone) {
                    "danger" -> tk.c("danger")
                    "warning" -> tk.c("warning")
                    "cyan" -> tk.c("cyan")
                    "emerald" -> tk.c("emerald_bright")
                    else -> tk.c("text_secondary")
                }
                val path = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
                D.rrFill(c, r, rad, D.a(s.fill, 0.86f))
                D.glowPath(c, path, D.a(tint, 0.32f), s.sw, 2.4f * u)
                D.rrGradient(c, r, rad, intArrayOf(D.a(tint, 0.28f), D.a(tint, 0.08f)))
                D.rrStroke(c, r, rad, D.a(tint, 0.75f), s.sw)
            }
            "key" -> {
                D.rrGradient(c, r, s.radius, intArrayOf(mixColors(s.fill, white, 0.08f), s.fill))
                D.rrStroke(c, r, s.radius, D.a(white, 0.20f), s.sw)
            }
            "circle" -> {
                val rad = s.radius
                D.rrGradient(c, r, rad, intArrayOf(mixColors(s.fill, s.accent, 0.28f), s.fill))
                D.rrStroke(c, r, rad, D.a(s.accent, 0.55f), s.sw)
            }
            "logo" -> {
                val path = Path().apply { addRoundRect(r, s.radius, s.radius, Path.Direction.CW) }
                D.glowPath(c, path, D.a(tk.c("primary"), 0.45f), 0.1f, 3.5f * u)
                D.rrGradient(c, r, s.radius, intArrayOf(tk.c("primary"), tk.c("cyan")))
                D.rrStroke(c, D.inset(r, 1f * u), s.radius, D.a(white, 0.35f), 1f * u)
            }
            "nav_indicator" -> {
                D.glowRound(c, r, r.height() / 2f, tk.c("primary"), 2f * u, 2f * u)
                D.rrFill(c, r, r.height() / 2f, tk.c("primary"))
            }
            "nav_active" -> {
                val i = D.inset(r, 3f * u)
                D.rrFill(c, i, i.height() / 2f, D.a(s.accent, 0.16f))
                D.rrStroke(c, i, i.height() / 2f, D.a(s.accent, 0.35f), 1f * u)
            }
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.bottom - u, r.right, r.bottom, D.a(white, 0.10f))
            }
            "bottom_nav" -> {
                // Floating frosted-glass dock.
                val dock = RectF(r.left + 10f * u, r.top + 5f * u, r.right - 10f * u, r.bottom - 6f * u)
                val rad = dock.height() / 2f
                val dockPath = Path().apply { addRoundRect(dock, rad, rad, Path.Direction.CW) }
                D.glowPath(c, dockPath, D.a(tk.c("primary"), 0.22f), s.sw, 3f * u)
                D.rrGradient(c, dock, rad, intArrayOf(D.a(mixColors(tk.c("surface"), white, 0.10f), 0.90f), D.a(tk.c("surface"), 0.86f)))
                D.rrStroke(c, dock, rad, D.a(white, 0.18f), s.sw)
                D.rrStroke(c, D.inset(dock, 1.5f * u), rad - 1.5f * u, D.a(white, 0.08f), 1f * u)
            }
            "dot" -> {
                val rad = min(r.width(), r.height()) / 2f
                if (s.tone != "neutral") D.dot(c, r.centerX(), r.centerY(), rad + 3f * u, D.a(s.accentBright, 0.28f))
                D.dot(c, r.centerX(), r.centerY(), rad, s.accentBright)
            }
        }
    }

    private fun pillGlow(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens, colors: IntArray, glow: Int) {
        val u = tk.density
        val rad = r.height() / 2f
        val path = Path().apply { addRoundRect(r, rad, rad, Path.Direction.CW) }
        D.glowPath(c, path, D.a(glow, 0.45f), 0.1f, 3f * u)
        D.rrGradient(c, r, rad, colors, vertical = false)
        D.rrStroke(c, D.inset(r, 1f * u), rad, D.a(tk.c("white"), 0.32f), 1f * u)
    }

    // ------------------------------------------------------------- Retro DOS
    fun dos(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        val white = tk.c("text_primary")
        fun block(target: RectF, fillColor: Int, borderColor: Int, borderW: Float, shadow: Boolean, inner: Boolean) {
            val sh = 4f * u
            val main: RectF
            if (shadow) {
                D.rectFill(c, target.left + sh, target.top + sh, target.right, target.bottom, 0xFF4A4A4A.toInt())
                main = RectF(target.left, target.top, target.right - sh, target.bottom - sh)
            } else {
                main = RectF(target)
            }
            if (main.width() <= 0f || main.height() <= 0f) return
            D.rectFill(c, main.left, main.top, main.right, main.bottom, fillColor)
            c.drawRect(main, D.stroke(borderColor, borderW))
            if (inner && main.width() > 10f * u && main.height() > 10f * u) {
                c.drawRect(D.inset(main, 3.5f * u), D.stroke(D.a(borderColor, 0.42f), 1f * u))
            }
        }
        when (s.kind) {
            "card" -> {
                if (s.role == "card_soft") {
                    block(r, s.fill, D.a(white, 0.55f), 1f * u, shadow = false, inner = false)
                } else {
                    block(r, s.fill, white, 2f * u, shadow = true, inner = true)
                }
            }
            "sheet" -> block(r, s.fill, white, 2f * u, shadow = true, inner = true)
            "screen" -> block(r, s.fill, white, 2f * u, shadow = true, inner = true)
            "chip", "pill", "chip_tone", "input" -> {
                val border = when {
                    s.role == "input" && s.border == tk.c("primary") -> tk.c("primary")
                    s.role == "chip_selected" -> tk.c("primary")
                    s.kind == "chip_tone" -> s.accentBright
                    else -> white
                }
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                c.drawRect(r, D.stroke(border, if (s.kind == "input" || s.kind == "chip") 1.5f * u else 1.2f * u))
            }
            "primary", "surface", "danger", "warning", "surface_danger", "power", "key" -> {
                val fillColor = when {
                    s.kind == "primary" -> tk.c("primary")
                    s.kind == "danger" -> tk.c("danger_solid")
                    s.kind == "warning" -> tk.c("warning")
                    s.kind == "surface_danger" -> tk.c("danger_dim")
                    s.kind == "surface" -> tk.c("surface_variant")
                    s.kind == "power" -> when (s.tone) {
                        "danger" -> tk.c("danger_solid")
                        "warning" -> tk.c("warning")
                        "cyan" -> tk.c("cyan")
                        "emerald" -> tk.c("emerald")
                        else -> 0xFF3A3A3A.toInt()
                    }
                    else -> if (s.role == "key_accent") tk.c("primary") else tk.c("surface_variant")
                }
                if (s.kind == "surface" && s.role != "button_surface") {
                    D.rectFill(c, r.left, r.top, r.right, r.bottom, fillColor)
                    c.drawRect(r, D.stroke(white, 1.5f * u))
                } else {
                    block(r, fillColor, white, 2f * u, shadow = true, inner = false)
                }
            }
            "circle" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                c.drawRect(r, D.stroke(s.accentStroke, 2f * u))
            }
            "logo" -> block(r, tk.c("primary"), white, 2f * u, shadow = true, inner = true)
            "nav_indicator" -> D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
            "nav_active" -> {
                // Bracketed active box, yellow like the DOS prompt.
                val box = D.inset(r, 4f * u)
                D.rectFill(c, box.left, box.top, box.right, box.bottom, 0xFF121212.toInt())
                c.drawRect(box, D.stroke(tk.c("primary"), 2f * u))
            }
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.bottom - 2f * u, r.right, r.bottom, white)
            }
            "bottom_nav" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.top, r.right, r.top + 2f * u, white)
            }
            "dot" -> D.dot(c, r.centerX(), r.centerY(), min(r.width(), r.height()) / 2f, s.accentBright)
        }
    }

    // ------------------------------------------------------------ Pixel Grid
    fun pixel(c: Canvas, r: RectF, s: Spec, tk: ThemeTokens) {
        val u = tk.density
        val white = tk.c("text_primary")
        val dots = if (s.role == "card_amber") D.a(s.accent, 0.85f) else D.a(tk.c("text_muted"), 0.85f)
        when (s.kind) {
            "card" -> {
                val rad = s.radius
                D.rrFill(c, r, rad, s.fill)
                D.rrStroke(c, r, rad, if (s.role == "card_amber") D.a(s.accent, 0.65f) else s.border, s.sw)
                if (s.role != "card_soft") {
                    D.cornerDots(c, r, dots, 2f * u, 2f * u, 6f * u)
                }
            }
            "sheet" -> {
                val path = D.topRoundedPath(r, s.radius)
                D.pathFill(c, path, s.fill)
                D.pathStroke(c, path, s.border, s.sw)
                D.rectFill(c, r.left + 18f * u, r.top + 14f * u, r.left + 42f * u, r.top + 17f * u, D.a(s.accent, 0.85f))
            }
            "screen" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.border, s.sw)
                D.cornerDots(c, r, D.a(white, 0.35f), 2f * u, 2f * u, 6f * u)
            }
            "chip", "pill", "chip_tone", "input" -> {
                val rad = min(s.radius, r.height() / 2f)
                D.rrFill(c, r, rad, s.fill)
                val border = when {
                    s.kind == "chip_tone" -> s.accentStroke
                    s.role == "input" && s.border == tk.c("primary") -> tk.c("primary")
                    s.role == "chip_selected" -> s.accent
                    else -> s.border
                }
                D.rrStroke(c, r, rad, border, s.sw)
                if (s.role == "chip_selected") {
                    D.rectFill(c, r.left + 3f * u, r.centerY() - 2f * u, r.left + 5f * u, r.centerY() + 2f * u, s.accent)
                }
            }
            "primary" -> {
                D.rrFill(c, r, s.radius, tk.c("danger_solid"))
                D.rrStroke(c, r, s.radius, D.brighten(tk.c("danger_solid"), 0.30f), 1f * u)
                D.rectFill(c, r.left + s.radius, r.bottom - 2f * u, r.right - s.radius, r.bottom, D.darken(tk.c("danger_solid"), 0.22f))
            }
            "surface" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.border, s.sw)
                D.cornerDots(c, r, D.a(tk.c("text_muted"), 0.9f), 1.8f * u, 2f * u, 5f * u)
            }
            "danger" -> {
                D.rrFill(c, r, s.radius, tk.c("danger_solid"))
                D.rrStroke(c, r, s.radius, D.brighten(tk.c("danger_solid"), 0.3f), 1f * u)
            }
            "warning" -> {
                D.rrFill(c, r, s.radius, tk.c("warning"))
                D.rrStroke(c, r, s.radius, D.brighten(tk.c("warning"), 0.3f), 1f * u)
            }
            "surface_danger" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.border, s.sw)
            }
            "power" -> {
                if (s.tone == "danger") {
                    D.rrFill(c, r, s.radius, tk.c("danger_solid"))
                    D.rrStroke(c, r, s.radius, D.brighten(tk.c("danger_solid"), 0.3f), 1f * u)
                    D.rectFill(c, r.left + s.radius, r.bottom - 2f * u, r.right - s.radius, r.bottom, D.darken(tk.c("danger_solid"), 0.22f))
                } else {
                    D.rrFill(c, r, s.radius, s.fill)
                    D.rrStroke(c, r, s.radius, if (s.tone == "neutral") s.border else D.a(s.accent, 0.45f), s.sw)
                    D.cornerDots(c, r, D.a(tk.c("text_muted"), 0.9f), 1.8f * u, 2f * u, 5f * u)
                    D.cornerAccent(c, r, s.accent, 2.4f * u, 6f * u, right = true, bottom = false)
                }
            }
            "key" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.border, s.sw)
            }
            "circle" -> {
                D.rrFill(c, r, s.radius, s.fill)
                D.rrStroke(c, r, s.radius, s.accentStroke, s.sw)
                D.rectFill(c, r.left + 3f * u, r.top + 3f * u, r.left + 5f * u, r.top + 5f * u, D.a(s.accent, 0.8f))
            }
            "logo" -> {
                D.rrGradient(c, r, s.radius, intArrayOf(tk.c("primary"), tk.c("cyan")))
                D.cornerDots(c, r, D.a(white, 0.5f), 1.6f * u, 2f * u, 5f * u)
            }
            "nav_indicator" -> D.rrFill(c, r, s.radius, s.fill)
            "nav_active" -> {
                // Pixel active tab: white rounded plate with a tiny pixel corner accent.
                val box = D.inset(r, 5f * u)
                val rad = 10f * u
                D.rrFill(c, box, rad, D.a(white, 0.07f))
                D.rrStroke(c, box, rad, D.a(white, 0.85f), 1.6f * u)
                D.rectFill(c, box.left + 5f * u, box.top + 5f * u, box.left + 7f * u, box.top + 7f * u, white)
                D.rectFill(c, box.right - 7f * u, box.bottom - 7f * u, box.right - 5f * u, box.bottom - 5f * u, white)
            }
            "header" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.bottom - u, r.right, r.bottom, s.border)
            }
            "bottom_nav" -> {
                D.rectFill(c, r.left, r.top, r.right, r.bottom, s.fill)
                D.rectFill(c, r.left, r.top, r.right, r.top + u, s.border)
            }
            "dot" -> D.dot(c, r.centerX(), r.centerY(), min(r.width(), r.height()) / 2f, s.accentBright)
        }
    }
}
