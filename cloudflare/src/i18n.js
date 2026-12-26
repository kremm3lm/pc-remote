// Bot-facing strings and compact formatters for the online (Telegram) mode.
// The chat language follows the user's Telegram language_code: Arabic locales
// get Arabic, everything else gets English.

export function langFor(code) {
  return typeof code === "string" && code.toLowerCase().startsWith("ar") ? "ar" : "en";
}

export function fmtBytes(n) {
  if (typeof n !== "number" || !Number.isFinite(n) || n < 0) return "—";
  const gib = n / 1024 ** 3;
  if (gib >= 1) return `${gib.toFixed(1)} GiB`;
  const mib = n / 1024 ** 2;
  return `${mib.toFixed(mib >= 10 ? 0 : 1)} MiB`;
}

export function fmtSpeed(mbps) {
  if (typeof mbps !== "number" || !Number.isFinite(mbps) || mbps < 0) return "—";
  if (mbps >= 1000) return `${(mbps / 1000).toFixed(1)} Gbps`;
  return `${mbps.toFixed(1)} Mbps`;
}

export function fmtUptime(seconds) {
  if (typeof seconds !== "number" || !Number.isFinite(seconds) || seconds < 0) return "—";
  const s = Math.floor(seconds);
  const d = Math.floor(s / 86400);
  const h = Math.floor((s % 86400) / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (d > 0) return `${d}d ${h}h ${m}m`;
  if (h > 0) return `${h}h ${m}m`;
  return `${m}m ${s % 60}s`;
}

const isNum = (value) => typeof value === "number" && Number.isFinite(value);

export function fmtUtcClock(timestamp) {
  let ms = Date.now();
  if (isNum(timestamp) && timestamp > 0) ms = timestamp > 1e12 ? timestamp : timestamp * 1000;
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return "—";
  const pad = (value) => String(value).padStart(2, "0");
  return `${pad(date.getUTCHours())}:${pad(date.getUTCMinutes())}:${pad(date.getUTCSeconds())} UTC`;
}

const POWER_WORDS = {
  ar: { shutdown: "إيقاف التشغيل", restart: "إعادة التشغيل", lock: "قفل الشاشة", cancel: "إلغاء الإيقاف المجدول" },
  en: { shutdown: "shut down", restart: "restart", lock: "lock the screen", cancel: "cancel a scheduled shutdown" },
};

const SHELL_WORDS = {
  ar: { powershell: "PowerShell", cmd: "CMD" },
  en: { powershell: "PowerShell", cmd: "CMD" },
};

export function powerWord(lang, action) {
  return (POWER_WORDS[lang] || POWER_WORDS.en)[action] || action;
}

function tempLine(temp) {
  return typeof temp === "number" && Number.isFinite(temp) ? `${Math.round(temp)}°C` : null;
}

// ----------------------------------------------------------- status warnings

export const STATUS_LIMITS = {
  cpuPercent: 85,
  ramPercent: 90,
  tempC: 85,
  hotspotC: 95,
  diskFreePercent: 10,
};

/** Clear warning lines for /status: CPU, RAM, high temperatures, low disks. */
export function statusWarnings(lang, d) {
  const ar = lang === "ar";
  const data = d && typeof d === "object" ? d : {};
  const warnings = [];
  if (isNum(data.cpu_percent) && data.cpu_percent > STATUS_LIMITS.cpuPercent) {
    warnings.push(ar
      ? `استهلاك المعالج مرتفع (${data.cpu_percent.toFixed(1)}%)`
      : `CPU usage is high (${data.cpu_percent.toFixed(1)}%)`);
  }
  if (isNum(data.memory_percent) && data.memory_percent > STATUS_LIMITS.ramPercent) {
    warnings.push(ar
      ? `استهلاك الذاكرة مرتفع (${data.memory_percent.toFixed(1)}%)`
      : `RAM usage is high (${data.memory_percent.toFixed(1)}%)`);
  }
  if (isNum(data.cpu_temp_c) && data.cpu_temp_c > STATUS_LIMITS.tempC) {
    warnings.push(ar
      ? `حرارة المعالج مرتفعة (${Math.round(data.cpu_temp_c)}°C)`
      : `CPU temperature is high (${Math.round(data.cpu_temp_c)}°C)`);
  }
  if (isNum(data.gpu_temp_c) && data.gpu_temp_c > STATUS_LIMITS.tempC) {
    warnings.push(ar
      ? `حرارة كرت الشاشة مرتفعة (${Math.round(data.gpu_temp_c)}°C)`
      : `GPU temperature is high (${Math.round(data.gpu_temp_c)}°C)`);
  }
  if (isNum(data.gpu_hotspot_c) && data.gpu_hotspot_c > STATUS_LIMITS.hotspotC) {
    warnings.push(ar
      ? `نقطة السخونة في كرت الشاشة مرتفعة (${Math.round(data.gpu_hotspot_c)}°C)`
      : `GPU hotspot temperature is high (${Math.round(data.gpu_hotspot_c)}°C)`);
  }
  for (const disk of Array.isArray(data.disks) ? data.disks : []) {
    if (!disk || typeof disk !== "object") continue;
    const total = isNum(disk.total) ? disk.total : 0;
    let freePct = null;
    if (total > 0 && isNum(disk.free)) freePct = (disk.free / total) * 100;
    else if (isNum(disk.percent)) freePct = 100 - disk.percent;
    if (freePct === null || freePct >= STATUS_LIMITS.diskFreePercent) continue;
    const label = cleanCell(disk.label || disk.mountpoint || disk.device) || "disk";
    const pct = Math.max(0, freePct).toFixed(1);
    warnings.push(ar
      ? `مساحة القرص ${label} منخفضة (${pct}% متبقية)`
      : `Disk ${label} is almost full (${pct}% free)`);
  }
  return warnings;
}

function topProcessPlain(process, kind, lang) {
  if (!process || typeof process !== "object") return "—";
  const parts = [];
  const name = cleanCell(process.name);
  if (name) parts.push(name);
  if (process.pid !== undefined && process.pid !== null) parts.push(`PID ${cleanCell(process.pid)}`);
  if (!parts.length) return "—";
  const bits = [];
  if (kind === "cpu") {
    bits.push(isNum(process.cpu_percent) ? `${process.cpu_percent.toFixed(1)}% CPU` : "—");
  } else {
    bits.push(isNum(process.memory_bytes) ? fmtBytes(process.memory_bytes) : "—");
    if (isNum(process.memory_percent)) bits.push(`${process.memory_percent.toFixed(1)}% ${lang === "ar" ? "من الذاكرة" : "of RAM"}`);
  }
  return `${parts.join(" (")}${parts.length > 1 ? ")" : ""} — ${bits.join(" • ")}`;
}

export function formatStatus(lang, d) {
  const ar = lang === "ar";
  const data = d && typeof d === "object" ? d : {};
  const lines = [];
  lines.push(ar ? `حالة الجهاز: ${data.hostname || "—"}` : `Device status: ${data.hostname || "—"}`);
  lines.push(`${data.os || "—"} ${data.os_version || ""}`.trim() + (ar ? ` • المستخدم: ${data.user || "—"}` : ` • User: ${data.user || "—"}`));
  lines.push((ar ? "آخر تحديث: " : "Last updated: ") + fmtUtcClock(data.updated_at));
  lines.push((ar ? "مدة التشغيل: " : "Uptime: ") + fmtUptime(data.uptime_seconds));
  for (const warning of statusWarnings(lang, data)) {
    lines.push((ar ? "تحذير: " : "Warning: ") + warning);
  }
  lines.push("");

  const cpuPct = isNum(data.cpu_percent) ? `${data.cpu_percent.toFixed(1)}%` : "—";
  lines.push(ar ? `المعالج (CPU): ${cpuPct}` : `CPU: ${cpuPct}`);
  if (data.cpu_name) lines.push(String(data.cpu_name));
  const cpuBits = [];
  if (data.cpu_physical || data.cpu_count) cpuBits.push(ar ? `${data.cpu_physical || "—"} أنوية / ${data.cpu_count || "—"} خيوط` : `${data.cpu_physical || "—"} cores / ${data.cpu_count || "—"} threads`);
  if (isNum(data.cpu_freq_mhz) && data.cpu_freq_mhz > 0) cpuBits.push(`${(data.cpu_freq_mhz / 1000).toFixed(2)} GHz`);
  if (cpuBits.length) lines.push(cpuBits.join(" • "));
  const ct = tempLine(data.cpu_temp_c);
  if (ct) lines.push((ar ? "حرارة المعالج: " : "CPU temp: ") + ct);
  lines.push("");

  if (data.gpu_name) {
    const gpuPct = isNum(data.gpu_percent) ? ` • ${data.gpu_percent.toFixed(1)}%` : "";
    lines.push((ar ? "كرت الشاشة (GPU): " : "GPU: ") + `${data.gpu_name}${gpuPct}`);
    const gpuBits = [];
    if (data.gpu_memory_total) gpuBits.push(`${fmtBytes(data.gpu_memory_used || 0)} / ${fmtBytes(data.gpu_memory_total)}`);
    const gt = tempLine(data.gpu_temp_c);
    if (gt) gpuBits.push((ar ? "الحرارة " : "Temp ") + gt);
    const gh = tempLine(data.gpu_hotspot_c);
    if (gh) gpuBits.push((ar ? "الهوت سبوت " : "Hotspot ") + gh);
    if (gpuBits.length) lines.push(gpuBits.join(" • "));
  } else {
    lines.push(ar ? "كرت الشاشة (GPU): غير متاح" : "GPU: unavailable");
  }
  lines.push("");

  const ramPct = isNum(data.memory_percent) ? `${data.memory_percent.toFixed(1)}%` : "—";
  lines.push((ar ? "الذاكرة (RAM): " : "RAM: ") + `${ramPct} • ${fmtBytes(data.memory_used)} / ${fmtBytes(data.memory_total)}`);
  if (isNum(data.swap_percent)) {
    lines.push((ar ? "ملف الترحيل: " : "Page file: ") + `${data.swap_percent.toFixed(1)}%`);
  }
  if (isNum(data.battery_percent)) {
    const plug = data.battery_plugged
      ? (ar ? "موصول بالكهرباء" : "plugged in")
      : (ar ? "على البطارية" : "on battery");
    lines.push((ar ? "البطارية: " : "Battery: ") + `${data.battery_percent}% • ${plug}`);
  }
  lines.push("");
  lines.push((ar ? "أعلى عملية (CPU): " : "Top CPU process: ") + topProcessPlain(data.top_cpu, "cpu", lang));
  lines.push((ar ? "أعلى عملية (RAM): " : "Top RAM process: ") + topProcessPlain(data.top_memory, "memory", lang));
  lines.push("");

  const net = data.network && typeof data.network === "object" ? data.network : {};
  lines.push(ar ? "الشبكة:" : "Network:");
  lines.push((ar ? "عنوان IP المحلي: " : "Local IP: ") + (cleanCell(net.local_ip) || "—"));
  lines.push((ar ? "شبكة Wi-Fi (SSID): " : "Wi-Fi (SSID): ") + (cleanCell(net.wifi_ssid) || "—"));
  lines.push((ar ? "سرعة التحميل: " : "Download: ") + fmtSpeed(net.download_mbps));
  lines.push((ar ? "سرعة الرفع: " : "Upload: ") + fmtSpeed(net.upload_mbps));
  return lines.join("\n");
}

// ---------------------------------------------------------------- rich HTML
// Used with Telegram Bot API rich messages (sendRichMessage): native bordered,
// striped tables that keep their alignment in both LTR and RTL chats. Every
// dynamic value is escaped; the plain-text formatters above stay as fallback.

function cleanCell(value) {
  return String(value ?? "").replace(/[\u0000-\u0008\u000b-\u001f\u007f]/g, " ").replace(/\s+/g, " ").trim();
}

export function escapeHtml(value) {
  return cleanCell(value)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function cell(value, fallback = "—") {
  const text = cleanCell(value);
  return escapeHtml(text || fallback);
}

function pctText(value) {
  return isNum(value) ? `${value.toFixed(1)}%` : "—";
}

function richLines(parts) {
  return parts.filter(Boolean).map(escapeHtml).join("<br>");
}

function topProcessRow(ar, process, kind) {
  const label = kind === "cpu"
    ? (ar ? "أعلى عملية (CPU)" : "Top CPU process")
    : (ar ? "أعلى عملية (RAM)" : "Top RAM process");
  if (!process || typeof process !== "object") {
    return `<tr><td><b>${label}</b></td><td>—</td><td>—</td></tr>`;
  }
  const name = escapeHtml(cleanCell(process.name) || "—");
  let usage = "—";
  let extra = "";
  if (kind === "cpu") {
    if (isNum(process.cpu_percent)) usage = `${process.cpu_percent.toFixed(1)}%`;
  } else {
    if (isNum(process.memory_bytes)) usage = fmtBytes(process.memory_bytes);
    if (isNum(process.memory_percent)) {
      extra = ar
        ? `${process.memory_percent.toFixed(1)}% من الذاكرة`
        : `${process.memory_percent.toFixed(1)}% of RAM`;
    }
  }
  const sub = [];
  if (process.pid !== undefined && process.pid !== null) sub.push(`PID ${cleanCell(process.pid)}`);
  if (extra) sub.push(extra);
  const details = `<b>${name}</b>${sub.length ? `<br><i>${escapeHtml(sub.join(" • "))}</i>` : ""}`;
  return `<tr><td><b>${label}</b></td><td><b>${escapeHtml(usage)}</b></td><td>${details}</td></tr>`;
}

function statusNetworkTable(ar, network) {
  const net = network && typeof network === "object" ? network : {};
  const ip = cleanCell(net.local_ip);
  const ssid = cleanCell(net.wifi_ssid);
  const rows = [
    `<tr><td>${ar ? "عنوان IP المحلي" : "Local IP"}</td><td>${ip ? `<code>${escapeHtml(ip)}</code>` : "—"}</td></tr>`,
    `<tr><td>${ar ? "شبكة Wi-Fi (SSID)" : "Wi-Fi (SSID)"}</td><td>${ssid ? escapeHtml(ssid) : "—"}</td></tr>`,
    `<tr><td>${ar ? "سرعة التحميل" : "Download"}</td><td>${escapeHtml(fmtSpeed(net.download_mbps))}</td></tr>`,
    `<tr><td>${ar ? "سرعة الرفع" : "Upload"}</td><td>${escapeHtml(fmtSpeed(net.upload_mbps))}</td></tr>`,
  ];
  return `<table bordered striped compact><caption>${ar ? "الشبكة" : "Network"}</caption>`
    + `<tr><th>${ar ? "البند" : "Item"}</th><th>${ar ? "القيمة" : "Value"}</th></tr>`
    + rows.join("")
    + "</table>";
}

export function formatStatusRich(lang, d) {
  const ar = lang === "ar";
  const data = d && typeof d === "object" ? d : {};
  const host = cell(data.hostname, "PC");
  const os = [data.os, data.os_version].map(cleanCell).filter(Boolean).join(" ");

  const systemRows = [
    `<tr><td>${ar ? "نظام التشغيل" : "OS"}</td><td>${cell(os)}</td></tr>`,
    `<tr><td>${ar ? "المستخدم" : "User"}</td><td>${cell(data.user)}</td></tr>`,
    `<tr><td>${ar ? "مدة التشغيل" : "Uptime"}</td><td>${escapeHtml(fmtUptime(data.uptime_seconds))}</td></tr>`,
  ].join("");

  const resources = [];

  const cpuBits = [];
  if (data.cpu_physical || data.cpu_count) {
    cpuBits.push(ar
      ? `${data.cpu_physical || "—"} أنوية / ${data.cpu_count || "—"} خيوط`
      : `${data.cpu_physical || "—"} cores / ${data.cpu_count || "—"} threads`);
  }
  if (isNum(data.cpu_freq_mhz) && data.cpu_freq_mhz > 0) {
    cpuBits.push(`${(data.cpu_freq_mhz / 1000).toFixed(2)} GHz`);
  }
  const ct = tempLine(data.cpu_temp_c);
  if (ct) cpuBits.push((ar ? "الحرارة " : "Temp ") + ct);
  const cpuDetails = richLines([cleanCell(data.cpu_name), cpuBits.join(" • ")]) || "—";
  resources.push(
    `<tr><td><b>${ar ? "المعالج (CPU)" : "CPU"}</b></td><td><b>${pctText(data.cpu_percent)}</b></td><td>${cpuDetails}</td></tr>`,
  );

  let gpuUsage = "—";
  let gpuDetails = ar ? "غير متاح" : "Unavailable";
  if (data.gpu_name) {
    gpuUsage = pctText(data.gpu_percent);
    const gpuBits = [];
    if (data.gpu_memory_total) gpuBits.push(`${fmtBytes(data.gpu_memory_used || 0)} / ${fmtBytes(data.gpu_memory_total)}`);
    const gt = tempLine(data.gpu_temp_c);
    if (gt) gpuBits.push((ar ? "الحرارة " : "Temp ") + gt);
    const gh = tempLine(data.gpu_hotspot_c);
    if (gh) gpuBits.push((ar ? "الهوت سبوت " : "Hotspot ") + gh);
    gpuDetails = richLines([cleanCell(data.gpu_name), gpuBits.join(" • ")]);
  }
  resources.push(
    `<tr><td><b>${ar ? "كرت الشاشة (GPU)" : "GPU"}</b></td><td><b>${gpuUsage}</b></td><td>${gpuDetails}</td></tr>`,
  );

  const ramDetails = ar
    ? `${fmtBytes(data.memory_used)} من ${fmtBytes(data.memory_total)}`
    : `${fmtBytes(data.memory_used)} of ${fmtBytes(data.memory_total)}`;
  resources.push(
    `<tr><td><b>${ar ? "الذاكرة (RAM)" : "RAM"}</b></td><td><b>${pctText(data.memory_percent)}</b></td><td>${escapeHtml(ramDetails)}</td></tr>`,
  );

  if (isNum(data.swap_percent)) {
    resources.push(
      `<tr><td><b>${ar ? "ملف الترحيل" : "Page file"}</b></td><td><b>${data.swap_percent.toFixed(1)}%</b></td><td>—</td></tr>`,
    );
  }
  if (isNum(data.battery_percent)) {
    const plug = data.battery_plugged
      ? (ar ? "موصول بالكهرباء" : "Plugged in")
      : (ar ? "على البطارية" : "On battery");
    resources.push(
      `<tr><td><b>${ar ? "البطارية" : "Battery"}</b></td><td><b>${Math.round(data.battery_percent)}%</b></td><td>${escapeHtml(plug)}</td></tr>`,
    );
  }
  resources.push(topProcessRow(ar, data.top_cpu, "cpu"));
  resources.push(topProcessRow(ar, data.top_memory, "memory"));

  const warnings = statusWarnings(lang, data);
  const warningBlock = warnings.length
    ? `<p><b>${ar ? "تحذيرات" : "Warnings"}</b><br>${warnings.map((w) => escapeHtml(`${ar ? "تحذير" : "Warning"}: ${w}`)).join("<br>")}</p>`
    : "";

  return [
    `<h3>${host}</h3>`,
    `<p>${ar ? "آخر تحديث: " : "Last updated: "}${escapeHtml(fmtUtcClock(data.updated_at))}</p>`,
    warningBlock,
    `<table bordered striped compact><caption>${ar ? "النظام" : "System"}</caption>${systemRows}</table>`,
    `<table bordered striped compact><caption>${ar ? "الموارد" : "Resources"}</caption>`,
    `<tr><th>${ar ? "المورد" : "Component"}</th><th>${ar ? "الاستخدام" : "Usage"}</th><th>${ar ? "التفاصيل" : "Details"}</th></tr>`,
    resources.join(""),
    "</table>",
    statusNetworkTable(ar, data.network),
  ].join("");
}

function processPageInfo(data, rows) {
  const total = isNum(data.total) ? data.total : rows.length;
  const limit = isNum(data.limit) && data.limit > 0 ? Math.floor(data.limit) : Math.max(rows.length, 1);
  const offset = isNum(data.offset) && data.offset > 0 ? Math.floor(data.offset) : 0;
  const pages = Math.max(1, Math.ceil(total / limit));
  const page = Math.min(pages, Math.floor(offset / limit) + 1);
  const start = total > 0 ? Math.min(total, offset + 1) : 0;
  const end = Math.min(total, offset + rows.length);
  return { total, limit, offset, pages, page, start, end };
}

export function formatProcessesRich(lang, data) {
  const ar = lang === "ar";
  const source = data && typeof data === "object" ? data : {};
  const rows = Array.isArray(source.processes) ? source.processes : [];
  const sortWord = source.sort === "memory"
    ? "RAM"
    : source.sort === "name"
      ? (ar ? "الاسم" : "name")
      : "CPU";
  const { total, pages, page, start, end } = processPageInfo(source, rows);
  const summary = ar
    ? `مرتبة حسب ${escapeHtml(sortWord)} • صفحة ${page} من ${pages}`
    : `Sorted by ${escapeHtml(sortWord)} • Page ${page} of ${pages}`;
  const showing = total > 0
    ? (ar ? `عرض ${start}–${end} من ${total}` : `Showing ${start}–${end} of ${total}`)
    : (ar ? "مفيش عمليات مطابقة." : "No matching processes.");
  const out = [
    `<h3>${ar ? "العمليات" : "Processes"}</h3>`,
    `<p>${summary}<br>${escapeHtml(showing)}</p>`,
  ];
  if (rows.length) {
    out.push(
      `<table bordered striped compact><tr><th>PID</th><th>${ar ? "العملية" : "Process"}</th><th>CPU</th><th>RAM</th></tr>`,
    );
    for (const p of rows) {
      const name = cell(p.name) + (p.protected ? `<br><i>${ar ? "محمية" : "protected"}</i>` : "");
      out.push(
        `<tr><td><code>${cell(p.pid)}</code></td><td>${name}</td><td>${pctText(p.cpu_percent ?? 0)}</td><td>${escapeHtml(fmtBytes(p.memory_bytes ?? 0))}</td></tr>`,
      );
    }
    out.push("</table>");
  }
  out.push(`<p>${ar ? "لقتل عملية:" : "To close a process:"} <code>/kill PID</code></p>`);
  return out.join("");
}

export function formatDisksRich(lang, data) {
  const ar = lang === "ar";
  const disks = Array.isArray(data.disks) ? data.disks : [];
  if (!disks.length) {
    return `<h3>${ar ? "الأقراص" : "Disks"}</h3><p>${ar ? "مفيش أقراص متاحة." : "No disks available."}</p>`;
  }
  const out = [
    `<h3>${ar ? `الأقراص (${disks.length})` : `Disks (${disks.length})`}</h3>`,
    `<table bordered striped compact><tr><th>${ar ? "القرص" : "Drive"}</th><th>${ar ? "الاستخدام" : "Usage"}</th><th>${ar ? "المستخدم / الإجمالي" : "Used / Total"}</th><th>${ar ? "المتاح" : "Free"}</th></tr>`,
  ];
  for (const d of disks) {
    const label = cell(d.label || d.mountpoint || d.device, "?");
    const tags = [];
    if (d.mountpoint) tags.push(cleanCell(d.mountpoint));
    if (d.fstype) tags.push(cleanCell(d.fstype));
    if (d.removable) tags.push(ar ? "قابلة للإزالة" : "removable");
    const drive = `<b>${label}</b>` + (tags.length ? `<br><i>${escapeHtml(tags.join(" • "))}</i>` : "");
    const usedPct = isNum(d.percent) ? `${d.percent}%` : "—";
    out.push(
      `<tr><td>${drive}</td><td><b>${escapeHtml(usedPct)}</b></td><td>${escapeHtml(`${fmtBytes(d.used)} / ${fmtBytes(d.total)}`)}</td><td>${escapeHtml(fmtBytes(d.free))}</td></tr>`,
    );
  }
  out.push("</table>");
  return out.join("");
}

export function formatDisks(lang, data) {
  const ar = lang === "ar";
  const disks = Array.isArray(data.disks) ? data.disks : [];
  if (!disks.length) return ar ? "مفيش أقراص متاحة." : "No disks available.";
  const out = [ar ? `الأقراص (${disks.length})` : `Disks (${disks.length})`];
  for (const d of disks) {
    const label = d.label || d.mountpoint || d.device || "?";
    const extra = [];
    if (d.fstype) extra.push(d.fstype);
    if (d.removable) extra.push(ar ? "قابلة للإزالة" : "removable");
    out.push("");
    out.push(`${label}${extra.length ? ` (${extra.join(" • ")})` : ""}`);
    out.push(ar
      ? `مستخدم ${d.percent ?? "—"}% • ${fmtBytes(d.used)} من ${fmtBytes(d.total)} • متاح ${fmtBytes(d.free)}`
      : `Used ${d.percent ?? "—"}% • ${fmtBytes(d.used)} of ${fmtBytes(d.total)} • free ${fmtBytes(d.free)}`);
  }
  return out.join("\n");
}

export function formatProcesses(lang, data) {
  const ar = lang === "ar";
  const source = data && typeof data === "object" ? data : {};
  const rows = Array.isArray(source.processes) ? source.processes : [];
  const sortWord = source.sort === "memory"
    ? "RAM"
    : source.sort === "name"
      ? (ar ? "الاسم" : "name")
      : "CPU";
  const { total, pages, page, start, end } = processPageInfo(source, rows);
  const out = [ar
    ? `العمليات — مرتبة حسب ${sortWord} • صفحة ${page} من ${pages}`
    : `Processes — sorted by ${sortWord} • Page ${page} of ${pages}`];
  if (!total) {
    out.push(ar ? "مفيش عمليات مطابقة." : "No matching processes.");
    return out.join("\n");
  }
  out.push(ar ? `عرض ${start}–${end} من ${total}` : `Showing ${start}–${end} of ${total}`);
  for (const p of rows) {
    const flags = [];
    if (p.protected) flags.push(ar ? "محمية" : "protected");
    const bits = [`CPU ${p.cpu_percent ?? 0}%`, `RAM ${fmtBytes(p.memory_bytes ?? 0)}`];
    if (flags.length) bits.push(flags.join(", "));
    out.push(`${p.pid} • ${p.name} • ${bits.join(" • ")}`);
  }
  out.push("");
  out.push(ar ? "لقتل عملية: /kill PID" : "To close a process: /kill PID");
  return out.join("\n");
}

// ------------------------------------------------------------- terminal output

export function formatTermHeader(shell, command) {
  const name = SHELL_WORDS.en[shell] || shell;
  return `${name} > ${command}`;
}

export function formatTermHeaderHtml(shell, command) {
  const name = SHELL_WORDS.en[shell] || shell;
  return `<b>${escapeHtml(name)}</b> &gt; <code>${escapeHtml(command)}</code>`;
}

export function formatTermFooter(lang, d) {
  const ar = lang === "ar";
  const bits = [];
  if (typeof d.exit_code === "number") bits.push(ar ? `كود الخروج: ${d.exit_code}` : `exit code: ${d.exit_code}`);
  if (d.timed_out) bits.push(ar ? "انتهى الوقت" : "timed out");
  if (d.cancelled) bits.push(ar ? "تم الإيقاف" : "cancelled");
  if (d.running) bits.push(ar ? "لسه شغال — استخدم /stop لإيقافه" : "still running — use /stop to cancel");
  if (d.truncated) bits.push(ar ? "المخرجات مقطوعة" : "output truncated");
  return bits.length ? `[${bits.join(" • ")}]` : "";
}

// Escapes terminal output for a Telegram HTML <pre> block while preserving
// newlines and tabs. Unlike escapeHtml (which collapses whitespace for
// tables), this keeps the command output layout intact.
export function escapeCode(value) {
  return String(value ?? "")
    .replace(/\r\n?/g, "\n")
    .replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

function codeCharWidth(ch) {
  return ch === "&" ? 5 : ch === "<" || ch === ">" ? 4 : 1;
}

// Split raw terminal output so every escaped chunk fits within `budget`
// characters (leaving room for the HTML wrapper and header/footer).
export function chunkCode(raw, budget = 3000) {
  const text = String(raw ?? "")
    .replace(/\r\n?/g, "\n")
    .replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, "");
  if (!text) return [""];
  const chars = Array.from(text);
  const chunks = [];
  let start = 0;
  while (start < chars.length) {
    let width = 0;
    let i = start;
    let lastBreak = -1;
    while (i < chars.length) {
      const w = codeCharWidth(chars[i]);
      if (width + w > budget) break;
      width += w;
      i++;
      if (chars[i - 1] === "\n") lastBreak = i;
    }
    if (i === start) i = start + 1;
    let end = i;
    if (i < chars.length && lastBreak > start) end = lastBreak;
    chunks.push(chars.slice(start, end).join(""));
    start = end;
  }
  return chunks;
}

const TERM_HEADER_COMMAND_CHARS = 160;
const TERM_CHUNK_BUDGET = 3000;

// Builds one or more HTML messages for a terminal result. Each message wraps
// its output in <pre> (a proper Telegram code block); the first also carries
// the shell/command header and the last carries the exit/status footer.
export function buildTermMessages(lang, shell, command, data) {
  const result = data && typeof data === "object" ? data : {};
  const output = String(result.output ?? "");
  const chunks = output ? chunkCode(output, TERM_CHUNK_BUDGET) : [""];
  const commandChars = Array.from(String(command ?? ""));
  const shownCommand = commandChars.length > TERM_HEADER_COMMAND_CHARS
    ? `${commandChars.slice(0, TERM_HEADER_COMMAND_CHARS).join("")}…`
    : commandChars.join("");
  const header = formatTermHeaderHtml(shell, shownCommand);
  const footer = formatTermFooter(lang, result);
  const total = chunks.length;
  return chunks.map((chunk, index) => {
    const parts = [];
    if (index === 0) parts.push(header);
    const body = escapeCode(chunk) || escapeHtml(t(lang, "term_empty"));
    parts.push(`<pre>${body}</pre>`);
    if (index === total - 1 && footer) parts.push(escapeHtml(footer));
    return parts.join("\n");
  });
}

const STRINGS = {
  ar: {
    menu_status: "الحالة",
    menu_processes: "العمليات",
    menu_disks: "الأقراص",
    menu_shot: "لقطة شاشة",
    menu_power: "الطاقة",
    menu_help: "مساعدة",
    menu_unlink: "إلغاء الربط",
    btn_confirm: "تأكيد",
    btn_cancel: "إلغاء",
    btn_back: "رجوع",
    btn_prev: "السابق",
    btn_next: "التالي",
    btn_repeat: "↻ إعادة الأمر",
    btn_unlink_yes: "أيوه، الغي الربط",
    welcome_linked: (v) => `تم الربط بجهاز: ${v.name}\nاختار من الأزرار، أو ابعت /help لعرض كل الأوامر.`,
    welcome_unlinked: () =>
      "أهلاً بيك في PC Remote Bot.\n\nعشان تربط الكمبيوتر:\n1. افتح برنامج PC Remote Agent على الكمبيوتر.\n2. هتلاقي كود ربط من 8 أرقام.\n3. ابعت الكود هنا في رسالة.\n\nملحوظة: الكمبيوتر لازم يكون شغال ومتصل بالنت.",
    start_usage: "ابعت كود الربط اللي ظاهر في برنامج PC Remote Agent على الكمبيوتر (8 أرقام).",
    code_invalid: "كود الربط غلط أو مش موجود. اتأكد من الكود اللي ظاهر في الـ Agent وجرب تاني.",
    code_offline: "الكود صح، بس الكمبيوتر مش متصل بالسيرفر دلوقتي. اتأكد إن الـ Agent شغال والنت تمام وجرب تاني.",
    code_taken: "الجهاز ده مربوط بحساب تلجرام تاني. لازم الحساب القديم يعمل /unlink الأول.",
    rate_limited: (v) => `محاولات كتير غلط. استنى ${v.minutes} دقيقة وجرب تاني.`,
    rebind_done: "تم ربط الكمبيوتر الجديد بحسابك. الكمبيوتر القديم اتفصل.",
    no_binding: "مفيش جهاز مربوط بحسابك. ابعت /start للتعليمات.",
    offline: "الكمبيوتر مش متصل دلوقتي. اتأكد إن الـ Agent شغال ومتصل بالنت.",
    timeout: "الكمبيوتر اتأخر في الرد. جرب تاني.",
    error_generic: (v) => `حصل خطأ: ${v.message}`,
    err_protected: "العملية دي محمية ومينفعش تتقفل.",
    err_access: "مفيش صلاحية كافية. شغّل الـ Agent كمسؤول (Administrator) وجرب تاني.",
    err_not_found: "العملية مش موجودة.",
    err_busy: "فيه أمر شغال بالفعل. استنى يخلص أو استخدم /stop.",
    unknown_text: "مش فاهم الأمر ده. استخدم الأزرار تحت أو ابعت /help.",
    help: () =>
      [
        "الأوامر المتاحة:",
        "/status — حالة الجهاز (مع تحذيرات وأعلى العمليات ومعلومات الشبكة)",
        "/processes [cpu|ram|name] — قائمة العمليات بصفحات",
        "/kill PID — قفل عملية",
        "/disks — مساحات الأقراص",
        "/shot — لقطة شاشة (لو فيه أكتر من شاشة هتختار)",
        "/term أمر — تشغيل أمر PowerShell",
        "/cmd أمر — تشغيل أمر CMD",
        "رد على رسالة مخرجات /term أو /cmd بأمر جديد لتشغيله مباشرة",
        "/stop — إيقاف الأمر الجاري",
        "/power — أزرار الطاقة",
        "/unlink — إلغاء ربط الكمبيوتر",
        "/help — المساعدة",
      ].join("\n"),
    kill_usage: "استخدم: /kill PID (مثال: /kill 1234)",
    kill_confirm: (v) => `تأكيد قفل العملية PID ${v.pid}؟`,
    kill_done: (v) => `تم: ${v.message}`,
    power_menu: "اختار أمر الطاقة:",
    power_confirm: (v) => `تأكيد: ${v.action}؟`,
    power_confirm_note: "الأمر هيتنفذ على الكمبيوتر بعد التأكيد.",
    power_sent: (v) => `تم إرسال أمر ${v.action}.`,
    power_failed: (v) => `فشل أمر ${v.action}: ${v.message}`,
    unlink_confirm: "متأكد إنك عايز تلغي ربط الكمبيوتر بالبوت؟",
    unlinked: "تم إلغاء الربط. تقدر تربط جهاز تاني في أي وقت بكود جديد من الـ Agent.",
    unlink_cancel: "تمام، الربط زي ما هو.",
    expired: "الرسالة دي قديمة أو الربط اتغير. ابعت /start من جديد.",
    callback_not_linked: "مفيش جهاز مربوط. ابعت /start.",
    term_usage: "اكتب الأمر بعد /term. مثال: /term systeminfo\nأو رد على رسالة مخرجات قديمة بأمر جديد لتشغيله مباشرة.",
    cmd_usage: "اكتب الأمر بعد /cmd. مثال: /cmd ipconfig\nأو رد على رسالة مخرجات قديمة بأمر جديد لتشغيله مباشرة.",
    term_empty: "(مفيش مخرجات)",
    term_exit: (v) => `[كود الخروج: ${v.code}]`,
    no_repeat: "مفيش أمر سابق لإعادته. استخدم /term أو /cmd.",
    stop_done: "تم إيقاف الأمر الجاري.",
    stop_idle: "مفيش أمر شغال دلوقتي.",
    shot_choose: "فيه أكتر من شاشة. اختار الشاشة اللي عايز تصورها:",
    shot_monitor: (v) => `شاشة ${v.n} — ${v.width}×${v.height}`,
    shot_primary: " • رئيسية",
    shot_caption: (v) => `لقطة شاشة — ${v.width}×${v.height}`,
    shot_caption_monitor: (v) => `لقطة شاشة — شاشة ${v.n} من ${v.count} — ${v.width}×${v.height}`,
    shot_failed: "مقدرتش آخد لقطة شاشة.",
    shot_sent: "تم إرسال لقطة الشاشة.",
    start_again: "ابعت /start.",
    agents_online: "الكمبيوتر متصل وجاهز.",
    back_menu: "القائمة:",
    private_only: "استخدم البوت في محادثة خاصة معاه.",
    cancelled: "تم الإلغاء.",
  },
  en: {
    menu_status: "Status",
    menu_processes: "Processes",
    menu_disks: "Disks",
    menu_shot: "Screenshot",
    menu_power: "Power",
    menu_help: "Help",
    menu_unlink: "Unlink",
    btn_confirm: "Confirm",
    btn_cancel: "Cancel",
    btn_back: "Back",
    btn_prev: "Previous",
    btn_next: "Next",
    btn_repeat: "↻ Repeat command",
    btn_unlink_yes: "Yes, unlink",
    welcome_linked: (v) => `Linked to: ${v.name}\nPick a button below, or send /help for all commands.`,
    welcome_unlinked: () =>
      "Welcome to PC Remote Bot.\n\nTo link your PC:\n1. Open PC Remote Agent on the PC.\n2. Find the 8-digit pairing code.\n3. Send the code here as a message.\n\nThe PC must be on and connected to the internet.",
    start_usage: "Send the pairing code shown in PC Remote Agent on your PC (8 digits).",
    code_invalid: "That pairing code is invalid or unknown. Check the code shown in the Agent and try again.",
    code_offline: "The code is valid, but the PC is not connected right now. Make sure the Agent is running and online, then try again.",
    code_taken: "This PC is already linked to another Telegram account. That account must /unlink it first.",
    rate_limited: (v) => `Too many wrong attempts. Wait ${v.minutes} minutes and try again.`,
    rebind_done: "Your new PC is linked. The previous PC was disconnected.",
    no_binding: "No PC is linked to your account. Send /start for instructions.",
    offline: "The PC is not connected right now. Make sure the Agent is running and online.",
    timeout: "The PC took too long to reply. Try again.",
    error_generic: (v) => `Error: ${v.message}`,
    err_protected: "That process is protected and cannot be closed.",
    err_access: "Permission denied. Run the Agent as administrator and try again.",
    err_not_found: "Process not found.",
    err_busy: "A command is already running. Wait for it to finish or use /stop.",
    unknown_text: "I don't understand that. Use the buttons below or send /help.",
    help: () =>
      [
        "Commands:",
        "/status — device status (warnings, top processes, network info)",
        "/processes [cpu|ram|name] — process list with pages",
        "/kill PID — close a process",
        "/disks — disk usage",
        "/shot — screenshot (asks which screen when there are several)",
        "/term command — run a PowerShell command",
        "/cmd command — run a CMD command",
        "Reply to a /term or /cmd output message with a new command to run it directly",
        "/stop — cancel the running command",
        "/power — power buttons",
        "/unlink — unlink this PC",
        "/help — this help",
      ].join("\n"),
    kill_usage: "Use: /kill PID (example: /kill 1234)",
    kill_confirm: (v) => `Close process PID ${v.pid}?`,
    kill_done: (v) => `Done: ${v.message}`,
    power_menu: "Choose a power action:",
    power_confirm: (v) => `Confirm: ${v.action}?`,
    power_confirm_note: "The action runs on the PC after you confirm.",
    power_sent: (v) => `${v.action} command sent.`,
    power_failed: (v) => `${v.action} failed: ${v.message}`,
    unlink_confirm: "Unlink this PC from the bot?",
    unlinked: "Unlinked. You can link another PC anytime with a new code from the Agent.",
    unlink_cancel: "OK, still linked.",
    expired: "This message is old or the link changed. Send /start again.",
    callback_not_linked: "No linked PC. Send /start.",
    term_usage: "Type the command after /term. Example: /term systeminfo\nOr reply to an old output message with a new command to run it directly.",
    cmd_usage: "Type the command after /cmd. Example: /cmd ipconfig\nOr reply to an old output message with a new command to run it directly.",
    term_empty: "(no output)",
    term_exit: (v) => `[exit code: ${v.code}]`,
    no_repeat: "No previous command to repeat. Use /term or /cmd.",
    stop_done: "Stopped the running command.",
    stop_idle: "No command is running right now.",
    shot_choose: "More than one screen found. Choose which monitor to capture:",
    shot_monitor: (v) => `Screen ${v.n} — ${v.width}×${v.height}`,
    shot_primary: " • primary",
    shot_caption: (v) => `Screenshot — ${v.width}×${v.height}`,
    shot_caption_monitor: (v) => `Screenshot — Screen ${v.n} of ${v.count} — ${v.width}×${v.height}`,
    shot_failed: "Could not take a screenshot.",
    shot_sent: "Screenshot sent.",
    start_again: "Send /start.",
    agents_online: "PC connected and ready.",
    back_menu: "Menu:",
    private_only: "Use the bot in a private chat.",
    cancelled: "Cancelled.",
  },
};

export function t(lang, key, vars = {}) {
  const table = STRINGS[lang] || STRINGS.en;
  const value = table[key] ?? STRINGS.en[key] ?? key;
  return typeof value === "function" ? value(vars) : value;
}

export function escapeText(value) {
  return String(value ?? "").replace(/[\u0000-\u0008\u000b-\u001f\u007f]/g, "").slice(0, 4000);
}

export function cleanName(value) {
  return String(value ?? "").replace(/[\u0000-\u001f\u007f]/g, " ").replace(/\s+/g, " ").trim().slice(0, 64) || "PC";
}
