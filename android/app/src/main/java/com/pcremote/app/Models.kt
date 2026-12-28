package com.pcremote.app

import org.json.JSONArray
import org.json.JSONObject

data class LoginResult(
    val token: String,
    val hostname: String,
    val version: String
)

data class SystemInfo(
    val hostname: String,
    val os: String,
    val user: String,
    val cpuPercent: Double,
    val cpuCount: Int,
    val cpuPhysical: Int,
    val cpuFreqMhz: Double?,
    val memoryTotal: Long,
    val memoryUsed: Long,
    val memoryAvailable: Long,
    val memoryPercent: Double,
    val uptimeSeconds: Long,
    val batteryPercent: Double?,
    val batteryPlugged: Boolean?,
    // Optional hardware telemetry added in agent 1.0.0; old agents omit these.
    val cpuName: String? = null,
    val gpuName: String? = null,
    val gpuPercent: Double? = null,
    val gpuMemoryUsed: Long? = null,
    val gpuMemoryTotal: Long? = null,
    // Optional temperatures in degrees Celsius (agent 1.0.0+); null = unavailable.
    val cpuTempC: Double? = null,
    val gpuTempC: Double? = null,
    val gpuHotspotC: Double? = null
)

data class DiskInfo(
    val label: String,
    val mountpoint: String,
    val fstype: String,
    val total: Long,
    val used: Long,
    val free: Long,
    val percent: Double,
    val removable: Boolean
)

data class ProcessInfo(
    val pid: Int,
    val name: String,
    val username: String?,
    val cpuPercent: Double,
    val memoryBytes: Long,
    val memoryPercent: Double,
    val protected: Boolean
)

data class ProcessList(
    val processes: List<ProcessInfo>,
    val total: Int
)

data class PowerResult(
    val ok: Boolean,
    val message: String,
    val dryRun: Boolean
)

data class TerminalExecResult(
    val ok: Boolean,
    val shell: String,
    val running: Boolean,
    val dryRun: Boolean,
    val message: String?
)

data class TerminalPollResult(
    val shell: String,
    val output: String,
    val next: Long,
    val running: Boolean,
    val alive: Boolean,
    val truncated: Boolean,
    val exitCode: Int?,
    val timedOut: Boolean,
    val cancelled: Boolean,
    val message: String?,
    val dryRun: Boolean
)

// ------------------------------------------------------------ clipboard sync

data class ClipboardState(
    val text: String,
    val available: Boolean,
    val truncated: Boolean,
    val length: Int,
    val totalLength: Int
)

data class ClipboardWriteResult(
    val ok: Boolean,
    val dryRun: Boolean,
    val length: Int
)

data class RemotePasteResult(
    val ok: Boolean,
    val dryRun: Boolean
)

// ------------------------------------------------------------ file transfer

data class FileRoot(
    val name: String,
    val letter: String,
    val path: String,
    val kind: String,
    val fstype: String,
    val free: Long,
    val total: Long
) {
    val removable: Boolean get() = kind == "removable"
}

data class FileRoots(
    val home: String,
    val roots: List<FileRoot>
)

data class FileEntry(
    val name: String,
    val path: String,
    val isDir: Boolean,
    val size: Long,
    val modified: Long
)

data class FileListing(
    val path: String,
    val parent: String?,
    val name: String,
    val entries: List<FileEntry>,
    val truncated: Boolean
)

data class UploadResult(
    val ok: Boolean,
    val dryRun: Boolean,
    val name: String,
    val path: String,
    val size: Long,
    val overwritten: Boolean
)

data class DeleteResult(
    val ok: Boolean,
    val dryRun: Boolean,
    val path: String,
    val kind: String
)

data class DownloadResult(
    val bytes: Long
)

data class FileOpResult(
    val ok: Boolean,
    val dryRun: Boolean,
    val name: String,
    val path: String,
    val newPath: String,
    val kind: String
)

// ------------------------------------------------------------ displays

data class MonitorInfo(
    val index: Int,
    val name: String,
    val device: String,
    val x: Int,
    val y: Int,
    val width: Int,
    val height: Int,
    val primary: Boolean
)

data class MonitorList(
    val monitors: List<MonitorInfo>,
    val primaryIndex: Int?
)

object Models {

    fun parseLogin(o: JSONObject): LoginResult = LoginResult(
        token = o.getString("token"),
        hostname = o.optString("hostname", "PC"),
        version = o.optString("version", "")
    )

    fun parseSystem(o: JSONObject): SystemInfo = SystemInfo(
        hostname = o.optString("hostname", "PC"),
        os = o.optString("os", "Windows"),
        user = o.optString("user", ""),
        cpuPercent = o.optDouble("cpu_percent", 0.0),
        cpuCount = o.optInt("cpu_count", 1),
        cpuPhysical = o.optInt("cpu_physical", 1),
        cpuFreqMhz = if (o.isNull("cpu_freq_mhz")) null else o.optDouble("cpu_freq_mhz"),
        memoryTotal = o.optLong("memory_total", 0L),
        memoryUsed = o.optLong("memory_used", 0L),
        memoryAvailable = o.optLong("memory_available", 0L),
        memoryPercent = o.optDouble("memory_percent", 0.0),
        uptimeSeconds = o.optLong("uptime_seconds", 0L),
        batteryPercent = if (o.isNull("battery_percent")) null else o.optDouble("battery_percent"),
        batteryPlugged = if (o.isNull("battery_plugged")) null else o.optBoolean("battery_plugged"),
        cpuName = optText(o, "cpu_name"),
        gpuName = optText(o, "gpu_name"),
        gpuPercent = optNumber(o, "gpu_percent"),
        gpuMemoryUsed = optLong(o, "gpu_memory_used"),
        gpuMemoryTotal = optLong(o, "gpu_memory_total"),
        cpuTempC = optNumber(o, "cpu_temp_c"),
        gpuTempC = optNumber(o, "gpu_temp_c"),
        gpuHotspotC = optNumber(o, "gpu_hotspot_c")
    )

    private fun optText(o: JSONObject, key: String): String? {
        if (o.isNull(key)) return null
        return o.optString(key, "").takeIf { it.isNotBlank() }
    }

    private fun optNumber(o: JSONObject, key: String): Double? {
        if (o.isNull(key)) return null
        val value = o.optDouble(key, Double.NaN)
        return if (value.isNaN() || value.isInfinite()) null else value
    }

    private fun optLong(o: JSONObject, key: String): Long? {
        if (o.isNull(key)) return null
        return if (o.has(key)) o.optLong(key) else null
    }

    fun parseDisks(o: JSONObject): List<DiskInfo> {
        val array = o.optJSONArray("disks") ?: JSONArray()
        val result = ArrayList<DiskInfo>(array.length())
        for (i in 0 until array.length()) {
            val d = array.optJSONObject(i) ?: continue
            result.add(
                DiskInfo(
                    label = d.optString("label", "?"),
                    mountpoint = d.optString("mountpoint", ""),
                    fstype = d.optString("fstype", ""),
                    total = d.optLong("total", 0L),
                    used = d.optLong("used", 0L),
                    free = d.optLong("free", 0L),
                    percent = d.optDouble("percent", 0.0),
                    removable = d.optBoolean("removable", false)
                )
            )
        }
        return result
    }

    fun parseProcessList(o: JSONObject): ProcessList {
        val array = o.optJSONArray("processes") ?: JSONArray()
        val result = ArrayList<ProcessInfo>(array.length())
        for (i in 0 until array.length()) {
            val p = array.optJSONObject(i) ?: continue
            result.add(
                ProcessInfo(
                    pid = p.optInt("pid", 0),
                    name = p.optString("name", "?"),
                    username = if (p.isNull("username")) null else p.optString("username"),
                    cpuPercent = p.optDouble("cpu_percent", 0.0),
                    memoryBytes = p.optLong("memory_bytes", 0L),
                    memoryPercent = p.optDouble("memory_percent", 0.0),
                    protected = p.optBoolean("protected", false)
                )
            )
        }
        return ProcessList(result, o.optInt("total", result.size))
    }

    fun parsePower(o: JSONObject): PowerResult = PowerResult(
        ok = o.optBoolean("ok", false),
        message = o.optString("message", ""),
        dryRun = o.optBoolean("dry_run", false)
    )

    fun parseKillMessage(o: JSONObject): String = o.optString("message", "Closed")

    fun parseTerminalExec(o: JSONObject): TerminalExecResult = TerminalExecResult(
        ok = o.optBoolean("ok", false),
        shell = o.optString("shell", ""),
        running = o.optBoolean("running", false),
        dryRun = o.optBoolean("dry_run", false),
        message = if (o.isNull("message")) null else o.optString("message")
    )

    fun parseTerminalPoll(o: JSONObject): TerminalPollResult = TerminalPollResult(
        shell = o.optString("shell", ""),
        output = o.optString("output", ""),
        next = o.optLong("next", 0L),
        running = o.optBoolean("running", false),
        alive = o.optBoolean("alive", false),
        truncated = o.optBoolean("truncated", false),
        exitCode = if (o.isNull("exit_code")) null else o.optInt("exit_code"),
        timedOut = o.optBoolean("timed_out", false),
        cancelled = o.optBoolean("cancelled", false),
        message = if (o.isNull("message")) null else o.optString("message"),
        dryRun = o.optBoolean("dry_run", false)
    )

    fun parseClipboard(o: JSONObject): ClipboardState {
        val text = o.optString("text", "")
        return ClipboardState(
            text = text,
            available = o.optBoolean("available", text.isNotEmpty()),
            truncated = o.optBoolean("truncated", false),
            length = o.optInt("length", text.length),
            totalLength = o.optInt("total_length", text.length)
        )
    }

    fun parseClipboardWrite(o: JSONObject): ClipboardWriteResult = ClipboardWriteResult(
        ok = o.optBoolean("ok", false),
        dryRun = o.optBoolean("dry_run", false),
        length = o.optInt("length", 0)
    )

    fun parseRemotePaste(o: JSONObject): RemotePasteResult = RemotePasteResult(
        ok = o.optBoolean("ok", false),
        dryRun = o.optBoolean("dry_run", false)
    )

    fun parseFileRoots(o: JSONObject): FileRoots {
        val array = o.optJSONArray("roots") ?: JSONArray()
        val roots = ArrayList<FileRoot>(array.length())
        for (i in 0 until array.length()) {
            val r = array.optJSONObject(i) ?: continue
            roots.add(
                FileRoot(
                    name = r.optString("name", ""),
                    letter = r.optString("letter", ""),
                    path = r.optString("path", ""),
                    kind = r.optString("kind", "fixed"),
                    fstype = r.optString("fstype", ""),
                    free = r.optLong("free", 0L),
                    total = r.optLong("total", 0L)
                )
            )
        }
        return FileRoots(home = o.optString("home", ""), roots = roots)
    }

    fun parseFileListing(o: JSONObject): FileListing {
        val array = o.optJSONArray("entries") ?: JSONArray()
        val entries = ArrayList<FileEntry>(array.length())
        for (i in 0 until array.length()) {
            val e = array.optJSONObject(i) ?: continue
            entries.add(
                FileEntry(
                    name = e.optString("name", ""),
                    path = e.optString("path", ""),
                    isDir = e.optBoolean("is_dir", false),
                    size = e.optLong("size", 0L),
                    modified = e.optLong("modified", 0L)
                )
            )
        }
        return FileListing(
            path = o.optString("path", ""),
            parent = if (o.isNull("parent")) null else optText(o, "parent"),
            name = o.optString("name", ""),
            entries = entries,
            truncated = o.optBoolean("truncated", false)
        )
    }

    fun parseUploadResult(o: JSONObject): UploadResult = UploadResult(
        ok = o.optBoolean("ok", false),
        dryRun = o.optBoolean("dry_run", false),
        name = o.optString("name", ""),
        path = o.optString("path", ""),
        size = o.optLong("size", 0L),
        overwritten = o.optBoolean("overwritten", false)
    )

    fun parseDeleteResult(o: JSONObject): DeleteResult = DeleteResult(
        ok = o.optBoolean("ok", false),
        dryRun = o.optBoolean("dry_run", false),
        path = o.optString("path", ""),
        kind = o.optString("kind", "")
    )

    fun parseFileOpResult(o: JSONObject): FileOpResult = FileOpResult(
        ok = o.optBoolean("ok", false),
        dryRun = o.optBoolean("dry_run", false),
        name = o.optString("name", ""),
        path = o.optString("path", ""),
        newPath = o.optString("new_path", ""),
        kind = o.optString("kind", "")
    )

    fun parseMonitors(o: JSONObject): MonitorList {
        val array = o.optJSONArray("monitors") ?: JSONArray()
        val monitors = ArrayList<MonitorInfo>(array.length())
        for (i in 0 until array.length()) {
            val m = array.optJSONObject(i) ?: continue
            monitors.add(
                MonitorInfo(
                    index = m.optInt("index", monitors.size),
                    name = m.optString("name", ""),
                    device = m.optString("device", ""),
                    x = m.optInt("x", 0),
                    y = m.optInt("y", 0),
                    width = m.optInt("width", 0),
                    height = m.optInt("height", 0),
                    primary = m.optBoolean("primary", false)
                )
            )
        }
        val primaryIndex = if (o.isNull("primary_index")) null else o.optInt("primary_index")
        return MonitorList(monitors = monitors, primaryIndex = primaryIndex)
    }
}
