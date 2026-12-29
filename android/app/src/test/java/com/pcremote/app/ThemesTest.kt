package com.pcremote.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.lang.reflect.Modifier

/** JVM tests for the selectable theme registry (ids, styles, swatches). */
class ThemesTest {

    @Test
    fun shipsTenThemesWithUniqueIdsAndStyles() {
        assertEquals(10, Themes.entries.size)
        assertEquals(10, Themes.entries.map { it.id }.toSet().size)
        assertEquals(10, Themes.entries.map { it.styleRes }.toSet().size)
        assertEquals(10, Themes.entries.map { it.nameRes }.toSet().size)
        assertTrue(Themes.entries.all { it.swatches.size == 4 })
        assertNotNull(Themes.entries.firstOrNull { it.id == Themes.DEFAULT_ID })
    }

    @Test
    fun normalizeFallsBackToObsidianForUnknownOrMissingIds() {
        assertEquals("obsidian", Themes.normalize(null))
        assertEquals("obsidian", Themes.normalize(""))
        assertEquals("obsidian", Themes.normalize("  "))
        assertEquals("obsidian", Themes.normalize("unknown-theme"))
        assertEquals("obsidian", Themes.normalize("obsidian"))
    }

    @Test
    fun normalizeAcceptsEveryThemeIdCaseInsensitively() {
        for (entry in Themes.entries) {
            assertEquals(entry.id, Themes.normalize(entry.id))
            assertEquals(entry.id, Themes.normalize("  ${entry.id.uppercase()}  "))
            assertEquals(entry, Themes.entry(entry.id))
        }
        assertEquals(Themes.entry("obsidian"), Themes.entry("no-such-theme"))
    }

    /**
     * Guards the theme-attribute contract: every ?attr/... used by a layout,
     * drawable or color selector must be declared in values/attrs.xml, and the
     * base Theme.PCRemote style must provide a value for every declared attr
     * (child themes inherit whatever they do not override).
     */
    @Test
    fun themeAttributesAreDeclaredAndProvidedByEveryTheme() {
        val resDir = java.io.File("src/main/res")
        assertTrue("res dir not found: ${resDir.absolutePath}", resDir.isDirectory)
        val factory = javax.xml.parsers.DocumentBuilderFactory.newInstance()
        fun parse(file: java.io.File) = factory.newDocumentBuilder().parse(file)

        val attrsDoc = parse(java.io.File(resDir, "values/attrs.xml"))
        val attrNodes = attrsDoc.getElementsByTagName("attr")
        val declared = (0 until attrNodes.length).map {
            (attrNodes.item(it) as org.w3c.dom.Element).getAttribute("name")
        }.toSet()
        assertTrue("no theme attrs declared", declared.size >= 60)

        val themesDoc = parse(java.io.File(resDir, "values/themes.xml"))
        val styleNodes = themesDoc.getElementsByTagName("style")
        val styles = (0 until styleNodes.length).associate { i ->
            val el = styleNodes.item(i) as org.w3c.dom.Element
            val items = el.getElementsByTagName("item")
            val keys = (0 until items.length).map {
                (items.item(it) as org.w3c.dom.Element).getAttribute("name")
            }.toSet()
            el.getAttribute("name") to keys
        }
        assertEquals("expected base theme + 9 child themes", 10, styles.size)
        val base = styles.getValue("Theme.PCRemote")
        assertEquals("base theme must provide every declared attr", declared, base)
        for ((name, keys) in styles) {
            assertTrue("$name overrides unknown attrs: ${keys - declared}", declared.containsAll(keys))
        }
        assertEquals(9, styles.keys.count { it.startsWith("Theme.PCRemote.") })

        val ref = Regex("\\?attr/([a-z0-9_]+)")
        val dirs = listOf("layout", "drawable", "color")
        var checked = 0
        for (dir in dirs) {
            val files = java.io.File(resDir, dir).listFiles { f -> f.name.endsWith(".xml") } ?: emptyArray()
            for (file in files) {
                val text = file.readText(Charsets.UTF_8)
                for (m in ref.findAll(text)) {
                    checked++
                    assertTrue(
                        "${file.name} references undeclared theme attr ${m.groupValues[1]}",
                        m.groupValues[1] in declared
                    )
                }
            }
        }
        assertTrue("expected theme attribute references in resources", checked > 100)
    }

    /**
     * Android inflates XML-root drawables with the no-arg constructor and then
     * calls Drawable.inflate(res, parser, attrs, theme) -- never the
     * (Context, AttributeSet) constructor. Both custom drawables must therefore
     * read their role/tone/mode attributes and keep Resources/Theme in inflate,
     * otherwise every card/button/bar paints nothing (or with wrong defaults).
     */
    @Test
    fun xmlRootDrawablesReadAttributesInInflate() {
        for (cls in listOf(ThemeFrameDrawable::class.java, ThemeBarDrawable::class.java)) {
            val noArg = cls.getDeclaredConstructor()
            assertTrue("${cls.simpleName} needs a public no-arg constructor", Modifier.isPublic(noArg.modifiers))
            val inflate = cls.getDeclaredMethod(
                "inflate",
                android.content.res.Resources::class.java,
                org.xmlpull.v1.XmlPullParser::class.java,
                android.util.AttributeSet::class.java,
                android.content.res.Resources.Theme::class.java,
            )
            assertEquals(cls, inflate.declaringClass)
        }
    }

    /** ThemeTokens resolves palette/dim attrs from generated R.attr tables (R8-safe). */
    @Test
    fun themeAttrIdTablesMatchGeneratedTokens() {
        assertEquals(45, ThemeAttrIds.colorNames.size)
        assertEquals(ThemeAttrIds.colorNames.size, ThemeAttrIds.colors.size)
        assertEquals(20, ThemeAttrIds.dimNames.size)
        assertEquals(ThemeAttrIds.dimNames.size, ThemeAttrIds.dims.size)
        assertTrue(ThemeAttrIds.colors.all { it != 0 })
        assertTrue(ThemeAttrIds.dims.all { it != 0 })
        assertTrue(ThemeAttrIds.themeId != 0)
    }
}
