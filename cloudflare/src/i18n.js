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

export function formatStatus(lang, d) {
  const ar = lang === "ar";
  const lines = [];
  lines.push(ar ? `حالة الجهاز: ${d.hostname || "—"}` : `Device status: ${d.hostname || "—"}`);
  lines.push(`${d.os || "—"} ${d.os_version || ""}`.trim() + (ar ? ` • المستخدم: ${d.user || "—"}` : ` • User: ${d.user || "—"}`));
  lines.push((ar ? "مدة التشغيل: " : "Uptime: ") + fmtUptime(d.uptime_seconds));
  lines.push("");

  const cpuPct = typeof d.cpu_percent === "number" ? `${d.cpu_percent.toFixed(1)}%` : "—";
  lines.push(ar ? `المعالج (CPU): ${cpuPct}` : `CPU: ${cpuPct}`);
  if (d.cpu_name) lines.push(String(d.cpu_name));
  const cpuBits = [];
  if (d.cpu_physical || d.cpu_count) cpuBits.push(ar ? `${d.cpu_physical || "—"} أنوية / ${d.cpu_count || "—"} خيوط` : `${d.cpu_physical || "—"} cores / ${d.cpu_count || "—"} threads`);
  if (typeof d.cpu_freq_mhz === "number" && d.cpu_freq_mhz > 0) cpuBits.push(`${(d.cpu_freq_mhz / 1000).toFixed(2)} GHz`);
  if (cpuBits.length) lines.push(cpuBits.join(" • "));
  const ct = tempLine(d.cpu_temp_c);
  if (ct) lines.push((ar ? "حرارة المعالج: " : "CPU temp: ") + ct);
  lines.push("");

  if (d.gpu_name) {
    const gpuPct = typeof d.gpu_percent === "number" ? ` • ${d.gpu_percent.toFixed(1)}%` : "";
    lines.push((ar ? "كرت الشاشة (GPU): " : "GPU: ") + `${d.gpu_name}${gpuPct}`);
    const gpuBits = [];
    if (d.gpu_memory_total) gpuBits.push(`${fmtBytes(d.gpu_memory_used || 0)} / ${fmtBytes(d.gpu_memory_total)}`);
    const gt = tempLine(d.gpu_temp_c);
    if (gt) gpuBits.push((ar ? "الحرارة " : "Temp ") + gt);
    const gh = tempLine(d.gpu_hotspot_c);
    if (gh) gpuBits.push((ar ? "الهوت سبوت " : "Hotspot ") + gh);
    if (gpuBits.length) lines.push(gpuBits.join(" • "));
  } else {
    lines.push(ar ? "كرت الشاشة (GPU): غير متاح" : "GPU: unavailable");
  }
  lines.push("");

  const ramPct = typeof d.memory_percent === "number" ? `${d.memory_percent.toFixed(1)}%` : "—";
  lines.push((ar ? "الذاكرة (RAM): " : "RAM: ") + `${ramPct} • ${fmtBytes(d.memory_used)} / ${fmtBytes(d.memory_total)}`);
  if (typeof d.swap_percent === "number") {
    lines.push((ar ? "ملف الترحيل: " : "Page file: ") + `${d.swap_percent.toFixed(1)}%`);
  }
  if (typeof d.battery_percent === "number") {
    const plug = d.battery_plugged
      ? (ar ? "موصول بالكهرباء" : "plugged in")
      : (ar ? "على البطارية" : "on battery");
    lines.push((ar ? "البطارية: " : "Battery: ") + `${d.battery_percent}% • ${plug}`);
  }
  return lines.join("\n");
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
  const rows = Array.isArray(data.processes) ? data.processes : [];
  const sortWord = data.sort === "memory"
    ? (ar ? "RAM" : "RAM")
    : data.sort === "name"
      ? (ar ? "الاسم" : "name")
      : "CPU";
  const out = [ar ? `العمليات — مرتبة حسب ${sortWord}` : `Processes — sorted by ${sortWord}`];
  if (!rows.length) {
    out.push(ar ? "مفيش عمليات مطابقة." : "No matching processes.");
    return out.join("\n");
  }
  out.push(ar ? `أعلى ${rows.length} من ${data.total ?? rows.length}` : `Top ${rows.length} of ${data.total ?? rows.length}`);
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

export function formatTermHeader(shell, command) {
  const name = SHELL_WORDS.en[shell] || shell;
  return `${name} > ${command}`;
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
        "/status — حالة الجهاز",
        "/processes [cpu|ram|name] — قائمة العمليات",
        "/kill PID — قفل عملية",
        "/disks — مساحات الأقراص",
        "/shot — لقطة شاشة",
        "/term أمر — تشغيل أمر PowerShell",
        "/cmd أمر — تشغيل أمر CMD",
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
    term_usage: "اكتب الأمر بعد /term. مثال: /term systeminfo",
    cmd_usage: "اكتب الأمر بعد /cmd. مثال: /cmd ipconfig",
    term_empty: "(مفيش مخرجات)",
    term_exit: (v) => `[كود الخروج: ${v.code}]`,
    stop_done: "تم إيقاف الأمر الجاري.",
    stop_idle: "مفيش أمر شغال دلوقتي.",
    shot_caption: (v) => `لقطة شاشة — ${v.width}×${v.height}`,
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
        "/status — device status",
        "/processes [cpu|ram|name] — process list",
        "/kill PID — close a process",
        "/disks — disk usage",
        "/shot — screenshot",
        "/term command — run a PowerShell command",
        "/cmd command — run a CMD command",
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
    term_usage: "Type the command after /term. Example: /term systeminfo",
    cmd_usage: "Type the command after /cmd. Example: /cmd ipconfig",
    term_empty: "(no output)",
    term_exit: (v) => `[exit code: ${v.code}]`,
    stop_done: "Stopped the running command.",
    stop_idle: "No command is running right now.",
    shot_caption: (v) => `Screenshot — ${v.width}×${v.height}`,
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
