package com.pcremote.app

import android.content.res.Resources
import java.util.Locale
import kotlin.math.abs
import kotlin.math.ln
import kotlin.math.pow
import kotlin.math.round

object Fmt {
    fun bytes(value: Long, decimals: Int = 1): String {
        if (value <= 0L) return "0 B"
        val units = arrayOf("B", "KB", "MB", "GB", "TB")
        val exp = (ln(value.toDouble()) / ln(1024.0)).toInt().coerceIn(0, units.lastIndex)
        if (exp == 0) return "$value B"
        val scaled = value / 1024.0.pow(exp)
        return String.format(Locale.US, "%.${decimals}f %s", scaled, units[exp])
    }

    /** Localized uptime using the app's string resources. */
    fun uptime(seconds: Long, res: Resources): String = uptime(
        seconds,
        res.getString(R.string.uptime_day_hour),
        res.getString(R.string.uptime_hour_min),
        res.getString(R.string.uptime_minutes),
        res.getString(R.string.uptime_under_minute),
    )

    /**
     * Formats uptime from templates such as "%1$d d %2$d h". Kept free of
     * Android types so the formatting can be unit-tested on the JVM.
     */
    fun uptime(seconds: Long, dayHour: String, hourMin: String, minutes: String, underMinute: String): String {
        val safe = seconds.coerceAtLeast(0)
        val days = safe / 86400
        val hours = (safe % 86400) / 3600
        val mins = (safe % 3600) / 60
        return when {
            days > 0 -> String.format(Locale.US, dayHour, days, hours)
            hours > 0 -> String.format(Locale.US, hourMin, hours, mins)
            mins > 0 -> String.format(Locale.US, minutes, mins)
            else -> underMinute
        }
    }

    fun percent(value: Double, decimals: Int = 0): String =
        String.format(Locale.US, "%.${decimals}f%%", value)

    fun number(value: Double, decimals: Int = 1): String =
        String.format(Locale.US, "%.${decimals}f", value)

    /** Temperature without its unit: whole degrees when close, else one decimal. */
    fun temperature(celsius: Double): String =
        if (abs(celsius - round(celsius)) < 0.05) number(celsius, 0) else number(celsius, 1)
}
