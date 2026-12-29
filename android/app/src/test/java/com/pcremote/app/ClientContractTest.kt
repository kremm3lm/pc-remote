package com.pcremote.app

import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

/**
 * JVM tests for the phone client's pure logic and (optionally) a live
 * round-trip against a running agent.
 *
 * The live test is skipped unless PC_REMOTE_TEST_URL and PC_REMOTE_TEST_PIN
 * are set. Start the agent with --dry-run before running it:
 *   PC_REMOTE_TEST_URL=http://127.0.0.1:18765 PC_REMOTE_TEST_PIN=123456
 */
class ClientContractTest {

    // ------------------------------------------------------------- pure logic
    private val uptimeAr = arrayOf("%1\$d يوم و %2\$d ساعة", "%1\$d ساعة و %2\$d دقيقة", "%1\$d دقيقة", "أقل من دقيقة")
    private val uptimeEn = arrayOf("%1\$d d %2\$d h", "%1\$d h %2\$d min", "%1\$d min", "less than a minute")

    @Test
    fun formatsBytesUptimeAndPercent() {
        assertEquals("0 B", Fmt.bytes(0))
        assertEquals("512 B", Fmt.bytes(512))
        assertEquals("1.0 KB", Fmt.bytes(1024))
        assertEquals("1.5 MB", Fmt.bytes(1024L * 1024 + 512L * 1024))
        assertEquals("2.0 GB", Fmt.bytes(2L * 1024 * 1024 * 1024))
        assertEquals("أقل من دقيقة", Fmt.uptime(30, uptimeAr[0], uptimeAr[1], uptimeAr[2], uptimeAr[3]))
        assertEquals("5 دقيقة", Fmt.uptime(5 * 60, uptimeAr[0], uptimeAr[1], uptimeAr[2], uptimeAr[3]))
        assertEquals("2 ساعة و 3 دقيقة", Fmt.uptime(2 * 3600 + 3 * 60 + 10, uptimeAr[0], uptimeAr[1], uptimeAr[2], uptimeAr[3]))
        assertEquals("1 يوم و 2 ساعة", Fmt.uptime(86400 + 2 * 3600 + 5, uptimeAr[0], uptimeAr[1], uptimeAr[2], uptimeAr[3]))
        assertEquals("less than a minute", Fmt.uptime(30, uptimeEn[0], uptimeEn[1], uptimeEn[2], uptimeEn[3]))
        assertEquals("5 min", Fmt.uptime(5 * 60, uptimeEn[0], uptimeEn[1], uptimeEn[2], uptimeEn[3]))
        assertEquals("2 h 3 min", Fmt.uptime(2 * 3600 + 3 * 60 + 10, uptimeEn[0], uptimeEn[1], uptimeEn[2], uptimeEn[3]))
        assertEquals("1 d 2 h", Fmt.uptime(86400 + 2 * 3600 + 5, uptimeEn[0], uptimeEn[1], uptimeEn[2], uptimeEn[3]))
        assertEquals("42.5%", Fmt.percent(42.5, 1))
        assertEquals("7%", Fmt.percent(7.0, 0))
        assertEquals("40", Fmt.temperature(40.0))
        assertEquals("35", Fmt.temperature(34.96))
        assertEquals("41.5", Fmt.temperature(41.5))
    }

    @Test
    fun resolvesLanguageModes() {
        assertEquals("system", Lang.normalizeMode(null))
        assertEquals("system", Lang.normalizeMode(""))
        assertEquals("system", Lang.normalizeMode("fr"))
        assertEquals("ar", Lang.normalizeMode(" AR "))
        assertEquals("en", Lang.normalizeMode("English"))
        assertEquals(java.util.Locale("ar"), Lang.localeFor("ar", java.util.Locale.FRENCH))
        assertEquals(java.util.Locale.ENGLISH, Lang.localeFor("en", java.util.Locale("ar")))
        assertEquals(java.util.Locale.FRENCH, Lang.localeFor("system", java.util.Locale.FRENCH))
        assertEquals("en", Lang.otherMode(true))
        assertEquals("ar", Lang.otherMode(false))
    }

    /**
     * Every string must exist in both languages with matching format
     * placeholders, and every @string/ used by a layout must exist. Reading the
     * XML files directly keeps this check runnable on the JVM.
     */
    @Test
    fun stringResourcesAreCompleteAndInSync() {
        val resDir = java.io.File("src/main/res")
        assertTrue("res dir not found: ${resDir.absolutePath}", resDir.isDirectory)
        fun readStrings(file: java.io.File): Map<String, String> {
            val doc = javax.xml.parsers.DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file)
            val nodes = doc.getElementsByTagName("string")
            val out = LinkedHashMap<String, String>()
            for (i in 0 until nodes.length) {
                val el = nodes.item(i) as org.w3c.dom.Element
                out[el.getAttribute("name")] = el.textContent
            }
            return out
        }
        val en = readStrings(java.io.File(resDir, "values/strings.xml"))
        val ar = readStrings(java.io.File(resDir, "values-ar/strings.xml"))
        assertEquals("English and Arabic keys differ", en.keys, ar.keys)
        val placeholder = Regex("%(\\d+)\\$[sd]")
        for ((key, enValue) in en) {
            val arValue = ar.getValue(key)
            assertTrue("empty English string: $key", enValue.isNotBlank())
            assertTrue("empty Arabic string: $key", arValue.isNotBlank())
            val enSlots = placeholder.findAll(enValue).map { it.groupValues[1] }.sorted()
            val arSlots = placeholder.findAll(arValue).map { it.groupValues[1] }.sorted()
            assertEquals("format placeholders differ for $key", enSlots.toList(), arSlots.toList())
            if (placeholder.containsMatchIn(enValue) || placeholder.containsMatchIn(arValue)) {
                // single-argument strings must still use %1$ to keep getString formatting predictable
                assertTrue("non-positional placeholder in $key", enValue.contains("%1\$") && arValue.contains("%1\$"))
            }
        }
        val layoutDir = java.io.File(resDir, "layout")
        val layoutFiles = layoutDir.listFiles { f -> f.name.endsWith(".xml") } ?: emptyArray()
        assertTrue(layoutFiles.isNotEmpty())
        val ref = Regex("@string/([A-Za-z0-9_]+)")
        for (file in layoutFiles) {
            val text = file.readText(Charsets.UTF_8)
            for (m in ref.findAll(text)) {
                assertTrue("${file.name} references missing string ${m.groupValues[1]}", en.containsKey(m.groupValues[1]))
            }
        }
    }

    /**
     * Android's LayoutInflater throws "You must supply a layout_width attribute."
     * when any view omits layout_width/layout_height, so every layout element
     * (except <include>/<merge>/<requestFocus>) must declare both. The generated
     * dashboards once dropped these on a few TextViews and crashed on launch.
     */
    @Test
    fun everyLayoutViewDeclaresLayoutWidthAndHeight() {
        val resDir = java.io.File("src/main/res")
        val layoutDir = java.io.File(resDir, "layout")
        val layoutFiles = layoutDir.listFiles { f -> f.name.endsWith(".xml") } ?: emptyArray()
        assertTrue("no layouts found in ${layoutDir.absolutePath}", layoutFiles.isNotEmpty())
        val skip = setOf("include", "merge", "requestFocus", "tag", "layout")
        val missing = ArrayList<String>()
        for (file in layoutFiles) {
            val doc = javax.xml.parsers.DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file)
            val nodes = doc.getElementsByTagName("*")
            for (i in 0 until nodes.length) {
                val el = nodes.item(i) as org.w3c.dom.Element
                if (el.tagName in skip) continue
                val w = el.getAttribute("android:layout_width")
                val h = el.getAttribute("android:layout_height")
                if (w.isNullOrBlank() || h.isNullOrBlank()) {
                    val id = el.getAttribute("android:id")
                    missing.add("${file.name}: <${el.tagName}> id=$id width='$w' height='$h'")
                }
            }
        }
        assertTrue(
            "views must declare layout_width and layout_height:\n" + missing.joinToString("\n"),
            missing.isEmpty()
        )
    }

    @Test
    fun normalizesServerAddress() {
        assertEquals("http://192.168.1.8:8765", ApiClient.normalizeBaseUrl("192.168.1.8"))
        assertEquals("http://192.168.1.8:8765", ApiClient.normalizeBaseUrl("  192.168.1.8/  "))
        assertEquals("http://192.168.1.8:9000", ApiClient.normalizeBaseUrl("http://192.168.1.8:9000/"))
        assertEquals("http://192.168.1.8:8765", ApiClient.normalizeBaseUrl("HTTP://192.168.1.8:8765"))
        assertEquals("https://pc.example.ts.net", ApiClient.normalizeBaseUrl("https://pc.example.ts.net/"))
        assertEquals("http://pc.example.com:8080/remote", ApiClient.normalizeBaseUrl("pc.example.com:8080/remote/"))
        assertNull(ApiClient.normalizeBaseUrl("   "))
        assertNull(ApiClient.normalizeBaseUrl("not a url"))
    }

    @Test
    fun buildsWebSocketUrl() {
        assertEquals(
            "ws://192.168.1.10:8765/ws/screen?token=abc%2B123",
            ApiClient.buildWsUrl("http://192.168.1.10:8765/", "abc+123")
        )
        assertEquals(
            "wss://pc.example.ts.net/ws/screen?token=t",
            ApiClient.buildWsUrl("https://pc.example.ts.net", "t")
        )
        assertEquals(
            "ws://192.168.1.10:8765/ws/screen?token=abc%2B123&monitor=1",
            ApiClient.buildWsUrl("http://192.168.1.10:8765/", "abc+123", 1)
        )
    }

    @Test
    fun parsesAgentPayloads() {
        val system = Models.parseSystem(
            JSONObject(
                """{"hostname":"DESKTOP-1","os":"Windows 11","user":"DESKTOP-1\\lolom",""" +
                    """"cpu_percent":12.5,"cpu_count":12,"cpu_physical":6,"cpu_freq_mhz":3600.0,""" +
                    """"memory_total":34359738368,"memory_used":17179869184,"memory_available":17179869184,""" +
                    """"memory_percent":50.0,"uptime_seconds":93784,"battery_percent":null,"battery_plugged":null}"""
            )
        )
        assertEquals("DESKTOP-1", system.hostname)
        assertEquals(12.5, system.cpuPercent, 0.001)
        assertEquals(12, system.cpuCount)
        assertEquals(34359738368L, system.memoryTotal)
        assertEquals(93784L, system.uptimeSeconds)
        assertNull(system.batteryPercent)
        assertNull(system.batteryPlugged)
        // Additive hardware fields are absent from older agents and stay null.
        assertNull(system.cpuName)
        assertNull(system.gpuName)
        assertNull(system.gpuPercent)
        assertNull(system.gpuMemoryUsed)
        assertNull(system.gpuMemoryTotal)
        assertNull(system.cpuTempC)
        assertNull(system.gpuTempC)
        assertNull(system.gpuHotspotC)

        val tower = Models.parseSystem(
            JSONObject(
                """{"hostname":"TOWER","os":"Windows 11","user":"TOWER\\lolom",""" +
                    """"cpu_percent":9.5,"cpu_count":12,"cpu_physical":6,"cpu_freq_mhz":3593.0,""" +
                    """"cpu_name":"AMD Ryzen 5 5500","gpu_name":"AMD Radeon RX 6800","gpu_percent":8.7,""" +
                    """"gpu_memory_used":1445576704,"gpu_memory_total":17163091968,""" +
                    """"cpu_temp_c":null,"gpu_temp_c":40.0,"gpu_hotspot_c":43.0,""" +
                    """"memory_total":25653329920,"memory_used":14540328842,"memory_available":11113001078,""" +
                    """"memory_percent":56.7,"uptime_seconds":100,"battery_percent":null,"battery_plugged":null}"""
            )
        )
        assertEquals("AMD Ryzen 5 5500", tower.cpuName)
        assertEquals("AMD Radeon RX 6800", tower.gpuName)
        assertEquals(8.7, tower.gpuPercent!!, 0.001)
        assertEquals(1445576704L, tower.gpuMemoryUsed)
        assertEquals(17163091968L, tower.gpuMemoryTotal)
        assertNull(tower.cpuTempC)
        assertEquals(40.0, tower.gpuTempC!!, 0.001)
        assertEquals(43.0, tower.gpuHotspotC!!, 0.001)
        assertNull(tower.batteryPercent)

        val hot = Models.parseSystem(
            JSONObject("""{"cpu_temp_c":41.5,"gpu_temp_c":72.0,"gpu_hotspot_c":88.5}""")
        )
        assertEquals(41.5, hot.cpuTempC!!, 0.001)
        assertEquals(72.0, hot.gpuTempC!!, 0.001)
        assertEquals(88.5, hot.gpuHotspotC!!, 0.001)

        // Explicit nulls and blank strings are treated as "not reported".
        val blank = Models.parseSystem(
            JSONObject(
                """{"hostname":"B","cpu_name":"  ","gpu_name":null,"gpu_percent":null,""" +
                    """"gpu_memory_used":null,"gpu_memory_total":null,"cpu_temp_c":null,""" +
                    """"gpu_temp_c":null,"gpu_hotspot_c":null}"""
            )
        )
        assertNull(blank.cpuName)
        assertNull(blank.gpuName)
        assertNull(blank.gpuPercent)
        assertNull(blank.gpuMemoryUsed)
        assertNull(blank.gpuMemoryTotal)
        assertNull(blank.cpuTempC)
        assertNull(blank.gpuTempC)
        assertNull(blank.gpuHotspotC)

        val laptop = Models.parseSystem(
            JSONObject("""{"hostname":"L","battery_percent":88,"battery_plugged":true}""")
        )
        assertEquals(88.0, laptop.batteryPercent!!, 0.001)
        assertTrue(laptop.batteryPlugged!!)

        val disks = Models.parseDisks(
            JSONObject(
                """{"disks":[{"device":"C:\\","mountpoint":"C:\\","label":"Windows","fstype":"NTFS",""" +
                    """"total":1000,"used":600,"free":400,"percent":60.0,"removable":false}]}"""
            )
        )
        assertEquals(1, disks.size)
        assertEquals("Windows", disks[0].label)
        assertEquals(60.0, disks[0].percent, 0.001)
        assertEquals(400L, disks[0].free)

        val list = Models.parseProcessList(
            JSONObject(
                """{"processes":[""" +
                    """{"pid":123,"name":"chrome.exe","username":"DESKTOP-1\\lolom","status":"running",""" +
                    """"cpu_percent":7.5,"memory_bytes":104857600,"memory_percent":0.3,"protected":false},""" +
                    """{"pid":4,"name":"System","username":null,"cpu_percent":0.0,"memory_bytes":4096,""" +
                    """"memory_percent":0.0,"protected":true}],"total":252,"limit":150,"sort":"cpu"}"""
            )
        )
        assertEquals(2, list.processes.size)
        assertEquals(252, list.total)
        assertEquals(123, list.processes[0].pid)
        assertEquals(104857600L, list.processes[0].memoryBytes)
        assertFalse(list.processes[0].protected)
        assertNull(list.processes[1].username)
        assertTrue(list.processes[1].protected)

        val power = Models.parsePower(JSONObject("""{"ok":true,"action":"lock","message":"x","dry_run":true}"""))
        assertTrue(power.ok)
        assertTrue(power.dryRun)
        assertEquals("Closed", Models.parseKillMessage(JSONObject("""{"ok":true,"pid":1,"message":"Closed"}""")))
    }

    @Test
    fun parsesTerminalPayloads() {
        val exec = Models.parseTerminalExec(
            JSONObject("""{"ok":true,"shell":"powershell","running":true,"dry_run":false}""")
        )
        assertTrue(exec.ok)
        assertTrue(exec.running)
        assertFalse(exec.dryRun)
        assertEquals("powershell", exec.shell)
        assertNull(exec.message)

        val dry = Models.parseTerminalExec(
            JSONObject("""{"ok":true,"shell":"cmd","running":false,"dry_run":true,"message":"Dry-run mode"}""")
        )
        assertTrue(dry.dryRun)
        assertFalse(dry.running)
        assertEquals("Dry-run mode", dry.message)

        val chunk = Models.parseTerminalPoll(
            JSONObject(
                """{"shell":"powershell","output":"مرحبا\n","next":13,"running":true,"alive":true,""" +
                    """"truncated":false,"exit_code":null,"timed_out":false,"cancelled":false,""" +
                    """"message":null,"dry_run":false}"""
            )
        )
        assertEquals("powershell", chunk.shell)
        assertEquals("مرحبا\n", chunk.output)
        assertEquals(13L, chunk.next)
        assertTrue(chunk.running)
        assertTrue(chunk.alive)
        assertFalse(chunk.truncated)
        assertNull(chunk.exitCode)
        assertNull(chunk.message)
        assertFalse(chunk.dryRun)

        val failed = Models.parseTerminalPoll(
            JSONObject(
                """{"shell":"cmd","output":"oops\r\n","next":6,"running":false,"alive":false,""" +
                    """"truncated":true,"exit_code":7,"timed_out":true,"cancelled":true,""" +
                    """"message":"Could not start CMD","dry_run":true}"""
            )
        )
        assertEquals(6L, failed.next)
        assertEquals(7, failed.exitCode)
        assertFalse(failed.running)
        assertTrue(failed.truncated)
        assertTrue(failed.timedOut)
        assertTrue(failed.cancelled)
        assertTrue(failed.dryRun)
        assertEquals("Could not start CMD", failed.message)
    }

    @Test
    fun parsesClipboardAndFilePayloads() {
        val clip = Models.parseClipboard(
            JSONObject("""{"text":"hello مرحبا","length":10,"total_length":12,"truncated":true,"available":true}""")
        )
        assertEquals("hello مرحبا", clip.text)
        assertEquals(10, clip.length)
        assertEquals(12, clip.totalLength)
        assertTrue(clip.truncated)
        assertTrue(clip.available)

        val empty = Models.parseClipboard(
            JSONObject("""{"text":"","length":0,"total_length":0,"truncated":false,"available":false}""")
        )
        assertEquals("", empty.text)
        assertFalse(empty.available)
        assertFalse(empty.truncated)

        val write = Models.parseClipboardWrite(JSONObject("""{"ok":true,"dry_run":true,"length":5}"""))
        assertTrue(write.ok)
        assertTrue(write.dryRun)
        assertEquals(5, write.length)

        val pasted = Models.parseRemotePaste(JSONObject("""{"ok":true,"dry_run":false}"""))
        assertTrue(pasted.ok)
        assertFalse(pasted.dryRun)

        val roots = Models.parseFileRoots(
            JSONObject(
                """{"home":"C:\\Users\\lolom","roots":[{"name":"Local Disk (C:)","letter":"C","path":"C:\\",""" +
                    """"kind":"fixed","fstype":"NTFS","free":1000,"total":4000},{"name":"USB","letter":"E",""" +
                    """"path":"E:\\","kind":"removable","fstype":"FAT32","free":10,"total":20}]}"""
            )
        )
        assertEquals("C:\\Users\\lolom", roots.home)
        assertEquals(2, roots.roots.size)
        assertFalse(roots.roots[0].removable)
        assertTrue(roots.roots[1].removable)
        assertEquals("NTFS", roots.roots[0].fstype)
        assertEquals(4000L, roots.roots[0].total)
        assertEquals(10L, roots.roots[1].free)

        val listing = Models.parseFileListing(
            JSONObject(
                """{"path":"C:\\Users\\lolom","parent":"C:\\Users","name":"lolom","truncated":true,"entries":[""" +
                    """{"name":"Docs","path":"C:\\Users\\lolom\\Docs","is_dir":true,"size":0,"modified":1700000000},""" +
                    """{"name":"a.txt","path":"C:\\Users\\lolom\\a.txt","is_dir":false,"size":12,"modified":0}]}"""
            )
        )
        assertEquals("C:\\Users\\lolom", listing.path)
        assertEquals("C:\\Users", listing.parent)
        assertTrue(listing.truncated)
        assertEquals(2, listing.entries.size)
        assertTrue(listing.entries[0].isDir)
        assertFalse(listing.entries[1].isDir)
        assertEquals(12L, listing.entries[1].size)

        val driveRoot = Models.parseFileListing(
            JSONObject("""{"path":"C:\\","parent":null,"name":"C:","entries":[]}""")
        )
        assertNull(driveRoot.parent)
        assertTrue(driveRoot.entries.isEmpty())
        assertFalse(driveRoot.truncated)

        val upload = Models.parseUploadResult(
            JSONObject("""{"ok":true,"dry_run":false,"name":"a.txt","path":"C:\\a.txt","size":12,"overwritten":true}""")
        )
        assertTrue(upload.ok)
        assertTrue(upload.overwritten)
        assertFalse(upload.dryRun)
        assertEquals(12L, upload.size)
        assertEquals("a.txt", upload.name)

        val delete = Models.parseDeleteResult(
            JSONObject("""{"ok":true,"dry_run":true,"path":"C:\\a.txt","kind":"file"}""")
        )
        assertTrue(delete.ok)
        assertTrue(delete.dryRun)
        assertEquals("file", delete.kind)

        val renamed = Models.parseFileOpResult(
            JSONObject(
                """{"ok":true,"dry_run":false,"name":"b.txt","path":"C:\\a.txt",""" +
                    """"new_path":"C:\\b.txt","kind":"file"}"""
            )
        )
        assertTrue(renamed.ok)
        assertFalse(renamed.dryRun)
        assertEquals("b.txt", renamed.name)
        assertEquals("C:\\a.txt", renamed.path)
        assertEquals("C:\\b.txt", renamed.newPath)
        assertEquals("file", renamed.kind)

        val folder = Models.parseFileOpResult(
            JSONObject(
                """{"ok":true,"dry_run":true,"name":"New","path":"C:\\New","new_path":"","kind":"dir"}"""
            )
        )
        assertTrue(folder.dryRun)
        assertEquals("C:\\New", folder.path)
        assertEquals("dir", folder.kind)

        val monitors = Models.parseMonitors(
            JSONObject(
                """{"primary_index":0,"monitors":[""" +
                    """{"index":0,"name":"Display 1","device":"\\\\.\\DISPLAY1","x":0,"y":0,""" +
                    """"width":1920,"height":1080,"primary":true},""" +
                    """{"index":1,"name":"Display 2","device":"\\\\.\\DISPLAY2","x":1920,"y":-200,""" +
                    """"width":2560,"height":1440,"primary":false}]}"""
            )
        )
        assertEquals(0, monitors.primaryIndex)
        assertEquals(2, monitors.monitors.size)
        assertEquals(1920, monitors.monitors[1].x)
        assertEquals(-200, monitors.monitors[1].y)
        assertEquals(2560, monitors.monitors[1].width)
        assertTrue(monitors.monitors[0].primary)
        assertFalse(monitors.monitors[1].primary)

        // Older agents / empty lists still parse cleanly.
        val none = Models.parseMonitors(JSONObject("""{"primary_index":null,"monitors":[]}"""))
        assertNull(none.primaryIndex)
        assertTrue(none.monitors.isEmpty())
    }

    @Test
    fun clipboardAndTransferHelpers() {
        assertEquals(1, Sync.utf8Length("a"))
        assertEquals(2, Sync.utf8Length("é"))
        assertEquals(10, Sync.utf8Length("مرحبا"))
        assertEquals(4, Sync.utf8Length("😀"))
        assertEquals(3, Sync.charCount("a😀b"))
        assertEquals(2, Sync.charCount("😀😀"))
        assertEquals(3, Sync.charCount("abc"))

        // Limit by characters without ever splitting a surrogate pair.
        assertEquals("a😀", Sync.limitChars("a😀b", 2))
        assertEquals("", Sync.limitChars("abc", 0))
        assertEquals("abc", Sync.limitChars("abc", 10))
        assertEquals("abc…", Sync.preview("abcdef", 3))
        assertEquals("abc", Sync.preview("abc", 3))
        assertEquals("😀😀…", Sync.preview("😀😀😀", 2))
        assertTrue(Sync.isTruncatedPreview("abcdef", 3))
        assertFalse(Sync.isTruncatedPreview("abc", 3))

        val entries = listOf(
            FileEntry("Docs", "C:\\Docs", true, 0, 0),
            FileEntry("Report.PDF", "C:\\Report.PDF", false, 100, 1700000000)
        )
        assertEquals("Docs", Sync.findConflict(entries, "docs")?.name)
        assertEquals("Report.PDF", Sync.findConflict(entries, "report.pdf")?.name)
        assertNull(Sync.findConflict(entries, "other.txt"))
        assertNull(Sync.findConflict(emptyList(), "docs"))

        assertEquals(-1, Sync.transferPercent(10, 0))
        assertEquals(-1, Sync.transferPercent(10, -5))
        assertEquals(0, Sync.transferPercent(0, 100))
        assertEquals(50, Sync.transferPercent(50, 100))
        assertEquals(100, Sync.transferPercent(150, 100))
        assertEquals(0, Sync.transferPercent(-10, 100))

        assertEquals("", Sync.formatModified(0))
        assertEquals("", Sync.formatModified(-5))
        val modified = Sync.formatModified(1_700_000_000)
        assertTrue("unexpected timestamp format: $modified", Regex("""\d{4}-\d{2}-\d{2} \d{2}:\d{2}""").matches(modified))
    }

    @Test
    fun filtersAndSortsFileEntries() {
        val entries = listOf(
            FileEntry("Docs", "C:\\Docs", true, 0, 10),
            FileEntry("b.txt", "C:\\b.txt", false, 50, 100),
            FileEntry("A.jpg", "C:\\A.jpg", false, 200, 300),
            FileEntry("archive", "C:\\archive", true, 0, 999),
            FileEntry("c.txt", "C:\\c.txt", false, 50, 400)
        )

        // Blank query keeps every entry untouched.
        assertEquals(entries, Sync.filterEntries(entries, "   "))
        assertEquals(listOf("b.txt", "c.txt"), Sync.filterEntries(entries, "TXT").map { it.name })
        assertEquals(listOf("A.jpg", "archive"), Sync.filterEntries(entries, "A").map { it.name })
        assertTrue(Sync.filterEntries(entries, "missing").isEmpty())

        // Name: folders first (case-insensitive), then files A -> Z.
        assertEquals(
            listOf("archive", "Docs", "A.jpg", "b.txt", "c.txt"),
            Sync.sortEntries(entries, Sync.SORT_NAME).map { it.name }
        )
        // Size: folders stay first by name; files largest first, ties by name.
        assertEquals(
            listOf("archive", "Docs", "A.jpg", "b.txt", "c.txt"),
            Sync.sortEntries(entries, Sync.SORT_SIZE).map { it.name }
        )
        // Date: folders still first; files newest first.
        assertEquals(
            listOf("archive", "Docs", "c.txt", "A.jpg", "b.txt"),
            Sync.sortEntries(entries, Sync.SORT_DATE).map { it.name }
        )
        // Unknown sort falls back to name order for files.
        assertEquals(
            listOf("archive", "Docs", "A.jpg", "b.txt", "c.txt"),
            Sync.sortEntries(entries, "bogus").map { it.name }
        )
        assertEquals(
            listOf("b.txt", "c.txt"),
            Sync.arrangeEntries(entries, "txt", Sync.SORT_NAME).map { it.name }
        )
    }

    @Test
    fun detectsPreviewableImages() {
        assertTrue(Sync.isImageFile("photo.jpg"))
        assertTrue(Sync.isImageFile("PHOTO.JPEG"))
        assertTrue(Sync.isImageFile("screen.png"))
        assertTrue(Sync.isImageFile("anim.webp"))
        assertTrue(Sync.isImageFile("loop.gif"))
        assertTrue(Sync.isImageFile("bitmap.bmp"))
        assertFalse(Sync.isImageFile("notes.txt"))
        assertFalse(Sync.isImageFile("README"))
        assertFalse(Sync.isImageFile(".png"))
        assertFalse(Sync.isImageFile("trailing."))
        assertEquals(20L * 1024L * 1024L, Sync.MAX_PREVIEW_BYTES)
    }

    // ------------------------------------------------------ live round trip
    @Test
    fun liveAgentRoundTrip() {
        val url = System.getenv("PC_REMOTE_TEST_URL").orEmpty()
        val pin = System.getenv("PC_REMOTE_TEST_PIN").orEmpty()
        assumeTrue("PC_REMOTE_TEST_URL / PC_REMOTE_TEST_PIN not set", url.isNotBlank() && pin.isNotBlank())

        // 1. Login: wrong PIN is 401, correct PIN returns a token.
        assertEquals(401, callError<LoginResult> { ApiClient.login(url, "000000", it) }.code)
        val login = call { ApiClient.login(url, pin, it) }
        assertTrue(login.token.isNotBlank())
        assertTrue(login.hostname.isNotBlank())

        val api = ApiClient(url, login.token)

        // 2. System stats parse into the dashboard model.
        val system = call { api.getSystem(it) }
        assertTrue(system.hostname.isNotBlank())
        assertTrue(system.cpuCount >= 1)
        assertTrue(system.memoryTotal > 0)
        assertTrue(system.uptimeSeconds > 0)
        assertTrue(system.cpuPercent in 0.0..100.0)

        // 3. Disks.
        val disks = call { api.getDisks(it) }
        assertTrue(disks.isNotEmpty())
        assertTrue(disks.all { it.total > 0 && it.percent in 0.0..100.0 })

        // 4. Processes: sorting, search and protected flags.
        val processes = call { api.getProcesses("cpu", "", it) }
        assertTrue(processes.processes.isNotEmpty())
        assertTrue(processes.total >= processes.processes.size)
        val byMemory = call { api.getProcesses("memory", "", it) }
        assertTrue(byMemory.processes.zipWithNext().all { (a, b) -> a.memoryBytes >= b.memoryBytes })
        val filtered = call { api.getProcesses("cpu", "e", it) }
        assertTrue(filtered.processes.isNotEmpty())
        assertTrue(filtered.processes.all { it.name.contains("e", ignoreCase = true) })
        val systemProcesses = call { api.getProcesses("name", "system", it) }
        assertTrue(systemProcesses.processes.any { it.protected })

        // 5. Power action in dry-run mode is accepted and not executed.
        val power = call { api.power("lock", it) }
        assertTrue(power.ok)
        assertTrue(power.dryRun)

        // 6. Killing a protected PID is refused.
        val protectedKill = callError<String> { api.killProcess(4, it) }
        assertEquals(403, protectedKill.code)
        assertTrue(protectedKill.message!!.isNotBlank())

        // 7. A bogus token is rejected by REST and by the WebSocket.
        val stale = ApiClient(url, "not-a-real-token")
        assertEquals(401, callError<SystemInfo> { stale.getSystem(it) }.code)

        val badWs = WsProbe(ApiClient.buildWsUrl(url, "not-a-real-token"))
        badWs.connect()
        assertTrue("bad-token socket was not closed", badWs.closedLatch.await(10, TimeUnit.SECONDS))
        assertEquals(4401, badWs.closedCode.get())

        // 8. Real screen stream: opens, sends JPEG frames, accepts commands.
        val ws = WsProbe(ApiClient.buildWsUrl(url, login.token))
        ws.connect()
        assertTrue("screen stream did not open (code=${ws.closedCode.get()})", ws.openLatch.await(10, TimeUnit.SECONDS))
        assertTrue("no screen frame received", ws.firstFrameLatch.await(20, TimeUnit.SECONDS))
        val first = ws.firstFrame!!
        assertTrue("frame is not a JPEG", first.size > 4 && first[0].toInt() and 0xFF == 0xFF && first[1].toInt() and 0xFF == 0xD8)
        val before = ws.frames.get()
        ws.send("""{"type":"click","x":0.5,"y":0.5,"button":"left","clicks":1}""")
        ws.send("""{"type":"scroll","amount":3}""")
        ws.send("""{"type":"hotkey","keys":["ctrl","a"]}""")
        ws.send("""{"type":"key","key":"esc"}""")
        ws.send("""{"type":"text","text":"مرحبا"}""")
        assertTrue("stream stopped after commands", ws.awaitFrames(before + 2, 10_000))
        ws.close()
        assertTrue("socket did not close cleanly", ws.closedLatch.await(10, TimeUnit.SECONDS))
        assertEquals(1000, ws.closedCode.get())

        // 9. Terminal: dry-run agents accept commands without executing them.
        val termExec = call { api.terminalExec("cmd", "echo android-live", it) }
        assertEquals("cmd", termExec.shell)
        assertTrue(termExec.ok)
        if (termExec.dryRun) {
            assertFalse(termExec.running)
            assertTrue(!termExec.message.isNullOrBlank())
            val poll = call { api.terminalPoll("cmd", 0, it) }
            assertTrue(poll.dryRun)
            assertFalse(poll.running)
            assertFalse(poll.alive)
            assertEquals("", poll.output)
            assertEquals(0L, poll.next)
            assertNull(poll.exitCode)
            assertFalse(call { api.terminalCancel("cmd", it) })
        }
        val badShell = callError<TerminalExecResult> { api.terminalExec("bash", "echo hi", it) }
        assertEquals(422, badShell.code)
        assertTrue(badShell.message!!.isNotBlank())
    }

    /**
     * Terminal round-trip: only touches the terminal endpoints so it is safe
     * against both a dry-run and a real agent (run it alone against a real agent).
     */
    @Test
    fun liveTerminalRoundTrip() {
        val url = System.getenv("PC_REMOTE_TEST_URL").orEmpty()
        val pin = System.getenv("PC_REMOTE_TEST_PIN").orEmpty()
        assumeTrue("PC_REMOTE_TEST_URL / PC_REMOTE_TEST_PIN not set", url.isNotBlank() && pin.isNotBlank())
        val login = call { ApiClient.login(url, pin, it) }
        val api = ApiClient(url, login.token)

        // Validation and auth apply in both modes.
        val stale = ApiClient(url, "not-a-real-token")
        assertEquals(401, callError<TerminalExecResult> { stale.terminalExec("cmd", "echo hi", it) }.code)
        assertEquals(401, callError<TerminalPollResult> { stale.terminalPoll("cmd", 0, it) }.code)
        assertEquals(401, callError<Boolean> { stale.terminalCancel("cmd", it) }.code)
        val badShell = callError<TerminalExecResult> { api.terminalExec("bash", "echo hi", it) }
        assertEquals(422, badShell.code)
        val empty = callError<TerminalExecResult> { api.terminalExec("cmd", "   ", it) }
        assertEquals(422, empty.code)

        val exec = call { api.terminalExec("cmd", "echo terminal-live", it) }
        assertEquals("cmd", exec.shell)
        assertTrue(exec.ok)
        if (exec.dryRun) {
            assertFalse(exec.running)
            assertTrue(!exec.message.isNullOrBlank())
            val poll = call { api.terminalPoll("cmd", 0, it) }
            assertTrue(poll.dryRun)
            assertFalse(poll.running)
            assertEquals("", poll.output)
            assertFalse(call { api.terminalCancel("cmd", it) })
            return
        }

        // Real agent: the command runs on a persistent CMD session.
        assertTrue(exec.running)
        val output = StringBuilder()
        var offset = 0L
        val end = System.currentTimeMillis() + 30_000
        while (true) {
            val poll = call { api.terminalPoll("cmd", offset, it) }
            output.append(poll.output)
            offset = poll.next
            if (!poll.running) {
                assertEquals(0, poll.exitCode)
                assertTrue(poll.alive)
                assertFalse(poll.cancelled || poll.timedOut || poll.truncated)
                break
            }
            assertTrue("terminal command did not finish", System.currentTimeMillis() < end)
            Thread.sleep(60)
        }
        assertEquals("terminal-live", output.toString().trim())

        // Session state persists between commands.
        val set = runTerminalCommand(api, "cmd", "set PCREMOTE_LIVE=42")
        assertEquals(0, set.second.exitCode)
        val echo = runTerminalCommand(api, "cmd", "echo %PCREMOTE_LIVE%")
        assertEquals("42", echo.first.trim())
        assertEquals(0, echo.second.exitCode)

        // Busy shell is rejected with 409, and cancel stops the running command.
        assertTrue(call { api.terminalExec("cmd", "ping -n 30 127.0.0.1 >nul", it) }.running)
        Thread.sleep(300)
        assertEquals(409, callError<TerminalExecResult> { api.terminalExec("cmd", "echo busy", it) }.code)
        assertTrue(call { api.terminalCancel("cmd", it) })
        var cancelled: TerminalPollResult? = null
        val cancelEnd = System.currentTimeMillis() + 15_000
        while (cancelled == null) {
            val poll = call { api.terminalPoll("cmd", 0, it) }
            if (!poll.running) {
                cancelled = poll
            } else {
                assertTrue("cancel did not stop the command", System.currentTimeMillis() < cancelEnd)
                Thread.sleep(60)
            }
        }
        assertTrue(cancelled.cancelled)
        assertFalse(cancelled.alive)
        assertFalse(cancelled.timedOut)

        // After cancel the next command starts a fresh session (CMD echoes
        // undefined variables literally).
        val fresh = runTerminalCommand(api, "cmd", "echo %PCREMOTE_LIVE%")
        assertEquals("%PCREMOTE_LIVE%", fresh.first.trim())
        assertEquals(0, fresh.second.exitCode)
        assertTrue(fresh.second.alive)

        // PowerShell runs on its own persistent session.
        val ps = runTerminalCommand(api, "powershell", "Write-Output 'ps-live'; Write-Output 'مرحبا'")
        assertEquals(listOf("ps-live", "مرحبا"), ps.first.lines().map { it.trim() }.filter { it.isNotEmpty() })
        assertEquals(0, ps.second.exitCode)
        assertTrue(ps.second.alive)
    }

    private fun runTerminalCommand(api: ApiClient, shell: String, command: String): Pair<String, TerminalPollResult> {
        val exec = call { api.terminalExec(shell, command, it) }
        assertEquals(shell, exec.shell)
        assertTrue(exec.ok)
        assertTrue(exec.running)
        val out = StringBuilder()
        var offset = 0L
        val end = System.currentTimeMillis() + 30_000
        while (true) {
            val poll = call { api.terminalPoll(shell, offset, it) }
            assertEquals(shell, poll.shell)
            out.append(poll.output)
            offset = poll.next
            if (!poll.running) return out.toString() to poll
            assertTrue("terminal command did not finish: $command", System.currentTimeMillis() < end)
            Thread.sleep(60)
        }
    }

    /**
     * Files + clipboard round-trip. Against a real agent it only reads (roots,
     * folders, folders that do not exist); side-effecting checks (clipboard
     * writes, quick paste, upload, delete) run only when the agent reports
     * dry-run mode, so nothing on the PC is actually changed.
     */
    @Test
    fun liveFilesAndClipboardRoundTrip() {
        val url = System.getenv("PC_REMOTE_TEST_URL").orEmpty()
        val pin = System.getenv("PC_REMOTE_TEST_PIN").orEmpty()
        assumeTrue("PC_REMOTE_TEST_URL / PC_REMOTE_TEST_PIN not set", url.isNotBlank() && pin.isNotBlank())
        val login = call { ApiClient.login(url, pin, it) }
        val api = ApiClient(url, login.token)
        val stale = ApiClient(url, "not-a-real-token")

        // Every new endpoint rejects a stale token.
        assertEquals(401, callError<FileRoots> { stale.getFileRoots(it) }.code)
        assertEquals(401, callError<FileListing> { stale.listFiles("C:\\", it) }.code)
        assertEquals(401, callError<ClipboardState> { stale.getClipboard(it) }.code)
        assertEquals(401, callError<ClipboardWriteResult> { stale.setClipboard("x", it) }.code)
        assertEquals(401, callError<RemotePasteResult> { stale.remotePaste(it) }.code)
        assertEquals(401, callError<RemotePasteResult> { stale.pasteText("x", it) }.code)
        assertEquals(401, callError<UploadResult> {
            stale.uploadFile("C:\\", "x", false, 1, { "x".byteInputStream() }, { _, _ -> }, it)
        }.code)
        assertEquals(401, callError<DeleteResult> { stale.deleteFile("C:\\x", it) }.code)
        assertEquals(401, callError<DownloadResult> {
            stale.downloadFile("C:\\x", { java.io.ByteArrayOutputStream() }, { _, _ -> }, it)
        }.code)

        // Validation that never touches the disk.
        assertEquals(422, callError<FileListing> { api.listFiles("", it) }.code)
        assertEquals(422, callError<RemotePasteResult> { api.pasteText("", it) }.code)
        assertEquals(422, callError<RemotePasteResult> { api.pasteText("x".repeat(2001), it) }.code)
        assertEquals(422, callError<DeleteResult> { api.deleteFile("", it) }.code)
        assertEquals(422, callError<UploadResult> {
            api.uploadFile("C:\\", "bad:name", false, 1, { "x".byteInputStream() }, { _, _ -> }, it)
        }.code)

        // Read-only: roots and folder listings.
        val roots = call { api.getFileRoots(it) }
        assertTrue(roots.roots.isNotEmpty())
        assertTrue(roots.roots.all { it.path.isNotBlank() && it.total >= 0 })
        assertTrue(roots.home.isNotBlank())
        val home = call { api.listFiles(roots.home, it) }
        assertEquals(roots.home.trimEnd('\\'), home.path.trimEnd('\\'))
        val missingDir = callError<FileListing> {
            api.listFiles(home.path.trimEnd('\\') + "\\pc-remote-missing-" + System.nanoTime(), it)
        }
        assertEquals(404, missingDir.code)
        assertTrue(missingDir.message!!.isNotBlank())

        // Whether the agent is in dry-run mode (a harmless probe command).
        val probe = call { api.terminalExec("cmd", "echo pc-remote-probe", it) }
        if (!probe.dryRun) return

        val stamp = "pc-remote-live-${System.nanoTime()}"
        val wrote = call { api.setClipboard(stamp, it) }
        assertTrue(wrote.ok)
        assertTrue(wrote.dryRun)
        assertEquals(Sync.charCount(stamp), wrote.length)
        val pasted = call { api.pasteText("مرحبا من الموبايل", it) }
        assertTrue(pasted.ok)
        assertTrue(pasted.dryRun)
        val ctrlV = call { api.remotePaste(it) }
        assertTrue(ctrlV.ok)
        assertTrue(ctrlV.dryRun)

        // Upload streams the body and reports progress up to the full size.
        val name = "pc-remote-live-${System.nanoTime()}.txt"
        val payload = "hello from android\n".repeat(64).toByteArray()
        val progress = AtomicReference<Pair<Long, Long>>(0L to -1L)
        val uploaded = call {
            api.uploadFile(home.path, name, false, payload.size.toLong(), { payload.inputStream() }, { sent, total ->
                progress.set(sent to total)
            }, it)
        }
        assertTrue(uploaded.ok)
        assertTrue(uploaded.dryRun)
        assertEquals(name, uploaded.name)
        assertEquals(payload.size.toLong(), progress.get().first)
        assertEquals(payload.size.toLong(), progress.get().second)

        // Nothing was written, so the uploaded name does not exist and a
        // download attempt fails with 404 without opening the phone side.
        val filePath = home.path.trimEnd('\\') + "\\" + name
        val sinkOpened = AtomicBoolean(false)
        val missingDownload = callError<DownloadResult> {
            api.downloadFile(filePath, { sinkOpened.set(true); java.io.ByteArrayOutputStream() }, { _, _ -> }, it)
        }
        assertEquals(404, missingDownload.code)
        assertFalse(sinkOpened.get())

        // An upload onto an existing folder is refused even in dry-run mode.
        val existingFolder = home.entries.firstOrNull { it.isDir }
        if (existingFolder != null) {
            val clash = callError<UploadResult> {
                api.uploadFile(home.path, existingFolder.name, false, 1, { "x".byteInputStream() }, { _, _ -> }, it)
            }
            assertEquals(409, clash.code)
            assertTrue(clash.message!!.contains("folder", ignoreCase = true))
            val noOverwrite = callError<UploadResult> {
                api.uploadFile(home.path, existingFolder.name, true, 1, { "x".byteInputStream() }, { _, _ -> }, it)
            }
            assertEquals(409, noOverwrite.code)
        }

        // Nothing was written, so deleting the uploaded name fails with 404.
        val missingDelete = callError<DeleteResult> { api.deleteFile(filePath, it) }
        assertEquals(404, missingDelete.code)
        assertTrue(missingDelete.message!!.isNotBlank())
    }

    // ---------------------------------------------------------------- helpers
    private fun <T> call(block: (ApiCallback<T>) -> Unit): T {
        val latch = CountDownLatch(1)
        val result = AtomicReference<T>()
        val failure = AtomicReference<ApiException>()
        block(object : ApiCallback<T> {
            override fun onSuccess(value: T) {
                result.set(value)
                latch.countDown()
            }

            override fun onError(error: ApiException) {
                failure.set(error)
                latch.countDown()
            }
        })
        assertTrue("timed out waiting for the agent", latch.await(25, TimeUnit.SECONDS))
        failure.get()?.let { throw AssertionError("unexpected error ${it.code}: ${it.message}") }
        return result.get() ?: throw AssertionError("callback returned no value")
    }

    private fun <T> callError(block: (ApiCallback<T>) -> Unit): ApiException {
        val latch = CountDownLatch(1)
        val failure = AtomicReference<ApiException>()
        block(object : ApiCallback<T> {
            override fun onSuccess(value: T) {
                latch.countDown()
            }

            override fun onError(error: ApiException) {
                failure.set(error)
                latch.countDown()
            }
        })
        assertTrue("timed out waiting for the agent", latch.await(25, TimeUnit.SECONDS))
        return failure.get() ?: throw AssertionError("expected an error but the call succeeded")
    }

    private class WsProbe(url: String) : WebSocketListener() {
        private val client = OkHttpClient.Builder()
            .readTimeout(0, TimeUnit.MILLISECONDS)
            .pingInterval(20, TimeUnit.SECONDS)
            .build()
        private val url = url
        private val socket = AtomicReference<WebSocket>()

        val openLatch = CountDownLatch(1)
        val firstFrameLatch = CountDownLatch(1)
        val closedLatch = CountDownLatch(1)
        val frames = AtomicInteger(0)
        val closedCode = AtomicInteger(0)

        @Volatile
        var firstFrame: ByteArray? = null

        fun connect() {
            socket.set(client.newWebSocket(Request.Builder().url(url).build(), this))
        }

        fun send(text: String) {
            socket.get()?.send(text)
        }

        fun close() {
            socket.get()?.close(1000, null)
        }

        fun awaitFrames(target: Int, timeoutMs: Long): Boolean {
            val end = System.currentTimeMillis() + timeoutMs
            while (System.currentTimeMillis() < end) {
                if (frames.get() >= target) return true
                Thread.sleep(25)
            }
            return frames.get() >= target
        }

        override fun onOpen(webSocket: WebSocket, response: Response) {
            openLatch.countDown()
        }

        override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
            if (firstFrame == null) firstFrame = bytes.toByteArray()
            frames.incrementAndGet()
            firstFrameLatch.countDown()
        }

        override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
            closedCode.set(code)
            webSocket.close(1000, null)
        }

        override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
            if (closedCode.get() == 0) closedCode.set(code)
            closedLatch.countDown()
        }

        override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
            if (closedCode.get() == 0) closedCode.set(response?.code ?: -1)
            closedLatch.countDown()
        }
    }
}
