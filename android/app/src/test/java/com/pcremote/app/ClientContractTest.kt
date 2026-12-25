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
