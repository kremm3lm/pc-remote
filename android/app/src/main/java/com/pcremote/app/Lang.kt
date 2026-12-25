package com.pcremote.app

import android.content.Context
import android.content.res.Configuration
import java.util.Locale

/**
 * App language handling.
 *
 * The app ships Arabic and English resources. By default ("system") the phone
 * language decides: Arabic phones get Arabic, everything else gets English.
 * The user can override this from Settings (or the button on the login screen);
 * the choice is stored in SharedPreferences and applied in [MainActivity.attachBaseContext].
 */
object Lang {
    const val MODE_SYSTEM = "system"
    const val MODE_ARABIC = "ar"
    const val MODE_ENGLISH = "en"

    fun normalizeMode(raw: String?): String = when (val value = raw?.trim()?.lowercase(Locale.ROOT).orEmpty()) {
        MODE_ARABIC, "arabic" -> MODE_ARABIC
        MODE_ENGLISH, "english" -> MODE_ENGLISH
        else -> if (value.startsWith("ar-")) MODE_ARABIC else if (value.startsWith("en-")) MODE_ENGLISH else MODE_SYSTEM
    }

    /** Locale to build the activity configuration with, given the stored mode. */
    fun localeFor(mode: String, systemLocale: Locale): Locale = when (normalizeMode(mode)) {
        MODE_ARABIC -> Locale("ar")
        MODE_ENGLISH -> Locale.ENGLISH
        else -> systemLocale
    }

    /** Wraps [base] with an overridden locale when the user picked a specific language. */
    fun wrap(base: Context, mode: String): Context {
        val normalized = normalizeMode(mode)
        if (normalized == MODE_SYSTEM) return base
        val locale = if (normalized == MODE_ARABIC) Locale("ar") else Locale.ENGLISH
        val config = Configuration(base.resources.configuration)
        config.setLocale(locale)
        return base.createConfigurationContext(config)
    }

    /** True when the activity's resources are currently Arabic. */
    fun isArabic(context: Context): Boolean {
        val locales = context.resources.configuration.locales
        val language = if (locales.isEmpty) Locale.getDefault().language else locales[0].language
        return language == "ar"
    }

    /** The opposite language mode for a one-tap switch button. */
    fun otherMode(arabicNow: Boolean): String = if (arabicNow) MODE_ENGLISH else MODE_ARABIC
}
