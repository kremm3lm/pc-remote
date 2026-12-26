//! Local file browsing and safe path helpers for the phone's Files screen.
//!
//! Only absolute Windows paths are accepted. Directories are canonicalised
//! (which resolves `..` and symlinks) before they are listed, uploaded to or
//! deleted, and drive roots can never be deleted. Uploads are streamed to a
//! temporary file by the HTTP handler and renamed into place only after the
//! whole body arrived, so a cancelled upload never leaves a partial file.

use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{json, Value};

use crate::system_ops::{get_disks, OperationError};

/// Maximum entries returned by one directory listing.
pub const MAX_LIST_ENTRIES: usize = 5000;
/// Maximum accepted length of a requested path, in characters.
pub const MAX_PATH_CHARS: usize = 4096;

/// Device names Windows reserves regardless of extension.
const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Removes Rust's `\\?\` (or `\\?\UNC\`) verbatim prefix for display.
pub fn strip_verbatim(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    }
}

/// Human-friendly form of a canonical path (no `\\?\` prefix).
pub fn display_path(path: &Path) -> String {
    strip_verbatim(&path.to_string_lossy())
}

fn map_io_error(err: &std::io::Error, subject: &str) -> OperationError {
    match err.kind() {
        std::io::ErrorKind::NotFound => OperationError::new(404, format!("{subject} not found")),
        std::io::ErrorKind::PermissionDenied => {
            OperationError::new(403, format!("Access denied ({subject})"))
        }
        _ => OperationError::new(500, format!("Could not access {subject}: {err}")),
    }
}

/// Validates the shape of a requested path without touching the disk.
pub fn normalize_request_path(raw: &str) -> Result<String, OperationError> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(OperationError::new(422, "path is required"));
    }
    if text.chars().count() > MAX_PATH_CHARS {
        return Err(OperationError::new(422, "path is too long"));
    }
    if text.contains('\0') {
        return Err(OperationError::new(422, "path contains invalid characters"));
    }
    if !Path::new(text).is_absolute() {
        return Err(OperationError::new(
            422,
            "path must be an absolute Windows path",
        ));
    }
    Ok(text.to_string())
}

/// Canonicalises an absolute path that must point at an existing folder.
pub fn resolve_dir(raw: &str) -> Result<PathBuf, OperationError> {
    let cleaned = normalize_request_path(raw)?;
    let canonical =
        fs::canonicalize(&cleaned).map_err(|err| map_io_error(&err, "Folder"))?;
    let meta = fs::metadata(&canonical).map_err(|err| map_io_error(&err, "Folder"))?;
    if !meta.is_dir() {
        return Err(OperationError::new(400, "Path is not a folder"));
    }
    Ok(canonical)
}

/// Canonicalises an absolute path that must point at an existing file.
pub fn resolve_file(raw: &str) -> Result<(PathBuf, Metadata), OperationError> {
    let cleaned = normalize_request_path(raw)?;
    let canonical = fs::canonicalize(&cleaned).map_err(|err| map_io_error(&err, "File"))?;
    let meta = fs::metadata(&canonical).map_err(|err| map_io_error(&err, "File"))?;
    if meta.is_dir() {
        return Err(OperationError::new(400, "Path is a folder, not a file"));
    }
    Ok((canonical, meta))
}

/// Validates a single new file name (no directory separators or traversal).
pub fn validate_file_name(raw: &str) -> Result<String, String> {
    if raw.is_empty() {
        return Err("File name must not be empty".to_string());
    }
    if raw == "." || raw == ".." {
        return Err("File name is not allowed".to_string());
    }
    if raw.chars().any(|ch| (ch as u32) < 32) {
        return Err("File name contains invalid characters".to_string());
    }
    if raw
        .chars()
        .any(|ch| matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
    {
        return Err("File name contains characters Windows does not allow".to_string());
    }
    if raw.ends_with('.') || raw.ends_with(' ') {
        return Err("File name must not end with a dot or a space".to_string());
    }
    if raw.encode_utf16().count() > 255 {
        return Err("File name is too long".to_string());
    }
    let stem = raw.split('.').next().unwrap_or(raw).trim_end().to_uppercase();
    if RESERVED_NAMES.contains(&stem.as_str()) {
        return Err("File name is reserved by Windows".to_string());
    }
    Ok(raw.to_string())
}

/// Content-Disposition header value with an ASCII fallback and RFC 5987 UTF-8 name.
pub fn content_disposition(name: &str) -> String {
    let mut fallback = String::new();
    for ch in name.chars() {
        if ch.is_ascii() && !ch.is_ascii_control() && ch != '"' && ch != '\\' {
            fallback.push(ch);
        } else {
            fallback.push('_');
        }
    }
    if fallback.is_empty() {
        fallback.push_str("download");
    }
    let mut encoded = String::new();
    for byte in name.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(*byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    format!("attachment; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}

/// Drives and the current user's home folder for the file browser root view.
pub fn list_roots() -> Value {
    let roots: Vec<Value> = get_disks()
        .into_iter()
        .map(|disk| {
            let mount = disk["mountpoint"].as_str().unwrap_or("").to_string();
            let removable = disk["removable"].as_bool().unwrap_or(false);
            let letter = mount.trim_end_matches(['\\', '/']).to_string();
            let kind = if removable { "removable" } else { "fixed" };
            let name = if removable {
                format!("Removable Disk ({letter})")
            } else {
                format!("Local Disk ({letter})")
            };
            json!({
                "name": name,
                "letter": letter,
                "path": mount,
                "kind": kind,
                "fstype": disk["fstype"].clone(),
                "free": disk["free"].clone(),
                "total": disk["total"].clone(),
            })
        })
        .collect();
    let home = std::env::var("USERPROFILE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(|value| strip_verbatim(value.trim()))
        .or_else(|| {
            std::env::current_dir()
                .ok()
                .map(|path| display_path(&path))
        })
        .unwrap_or_default();
    json!({ "home": home, "roots": roots })
}

fn modified_seconds(meta: &Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Lists a folder: folders first, then files, case-insensitive by name.
pub fn list_directory(raw_path: &str) -> Result<Value, OperationError> {
    let dir = resolve_dir(raw_path)?;
    let read = fs::read_dir(&dir).map_err(|err| map_io_error(&err, "Folder"))?;
    let mut entries: Vec<Value> = Vec::new();
    let mut truncated = false;
    for item in read {
        if entries.len() >= MAX_LIST_ENTRIES {
            truncated = true;
            break;
        }
        let Ok(entry) = item else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.is_empty() {
            continue;
        }
        let full = entry.path();
        // Follow junctions/symlinks for classification; skip broken links.
        let meta = match fs::metadata(&full).or_else(|_| entry.metadata()) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        let is_dir = meta.is_dir();
        entries.push(json!({
            "name": name,
            "path": display_path(&full),
            "is_dir": is_dir,
            "size": if is_dir { 0 } else { meta.len() },
            "modified": modified_seconds(&meta),
        }));
    }
    entries.sort_by(|a, b| {
        let dir_a = a["is_dir"].as_bool().unwrap_or(false);
        let dir_b = b["is_dir"].as_bool().unwrap_or(false);
        dir_b.cmp(&dir_a).then_with(|| {
            let name_a = a["name"].as_str().unwrap_or("").to_lowercase();
            let name_b = b["name"].as_str().unwrap_or("").to_lowercase();
            name_a.cmp(&name_b)
        })
    });
    let parent = dir.parent().map(display_path);
    let name = dir
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| display_path(&dir));
    Ok(json!({
        "path": display_path(&dir),
        "parent": parent,
        "name": name,
        "entries": entries,
        "truncated": truncated,
    }))
}

/// Deletes a file or a folder (with its contents). Drive roots are refused.
pub fn delete_path(raw_path: &str, dry_run: bool) -> Result<Value, OperationError> {
    let cleaned = normalize_request_path(raw_path)?;
    let canonical = fs::canonicalize(&cleaned).map_err(|err| map_io_error(&err, "Item"))?;
    if canonical.parent().is_none() {
        return Err(OperationError::new(400, "Cannot delete a drive root"));
    }
    let link_meta =
        fs::symlink_metadata(&canonical).map_err(|err| map_io_error(&err, "Item"))?;
    let is_dir = link_meta.is_dir();
    let kind = if is_dir { "dir" } else { "file" };
    let display = display_path(&canonical);
    if dry_run {
        return Ok(json!({
            "ok": true,
            "dry_run": true,
            "path": display,
            "kind": kind,
        }));
    }
    let outcome = if is_dir {
        fs::remove_dir_all(&canonical)
    } else {
        fs::remove_file(&canonical)
    };
    if let Err(err) = outcome {
        let mapped = map_io_error(&err, "Item");
        let label = if is_dir { "folder" } else { "file" };
        return Err(OperationError::new(
            mapped.status,
            format!("Could not delete {label}: {}", mapped.detail),
        ));
    }
    Ok(json!({
        "ok": true,
        "dry_run": false,
        "path": display,
        "kind": kind,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let count = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "pc-remote-files-{tag}-{}-{nanos}-{count}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn validates_file_names() {
        for good in ["report.pdf", "صورة.png", "a.b.c", "COM10.txt", "notes (final).md"] {
            assert_eq!(validate_file_name(good).unwrap(), good, "should accept {good:?}");
        }
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            "a\\b",
            "..\\evil.txt",
            "con",
            "CON.txt",
            "lpt1.log",
            "trail.",
            "trail ",
            "bad:name",
            "bad*name",
            "bad?name",
            "bad\"name",
            "line\nbreak",
            "<tag>",
            "pipe|name",
            &"a".repeat(256),
        ] {
            assert!(
                validate_file_name(bad).is_err(),
                "should reject {bad:?}"
            );
        }
    }

    #[test]
    fn strips_verbatim_prefixes() {
        assert_eq!(strip_verbatim(r"\\?\C:\Users\PC"), r"C:\Users\PC");
        assert_eq!(strip_verbatim(r"\\?\UNC\server\share"), r"\\server\share");
        assert_eq!(strip_verbatim(r"C:\Users\PC"), r"C:\Users\PC");
        assert_eq!(strip_verbatim(r"\\server\share"), r"\\server\share");
    }

    #[test]
    fn builds_content_disposition() {
        assert_eq!(
            content_disposition("report.pdf"),
            "attachment; filename=\"report.pdf\"; filename*=UTF-8''report.pdf"
        );
        assert_eq!(
            content_disposition("صورة 1.png"),
            "attachment; filename=\"____ 1.png\"; filename*=UTF-8''%D8%B5%D9%88%D8%B1%D8%A9%201.png"
        );
        assert_eq!(
            content_disposition("a\"b\\c;d.txt"),
            "attachment; filename=\"a_b_c;d.txt\"; filename*=UTF-8''a%22b%5Cc%3Bd.txt"
        );
    }

    #[test]
    fn lists_folders_first_and_reads_parent() {
        let dir = temp_dir("list");
        fs::create_dir_all(dir.join("zeta")).unwrap();
        fs::create_dir_all(dir.join("Alpha")).unwrap();
        fs::write(dir.join("b.txt"), b"hello").unwrap();
        fs::write(dir.join("A.txt"), b"hi").unwrap();

        let listing = list_directory(&dir.to_string_lossy()).unwrap();
        let display = display_path(&fs::canonicalize(&dir).unwrap());
        assert_eq!(listing["path"], display);
        assert!(!listing["path"].as_str().unwrap().starts_with(r"\\?\"));
        let dir_name = dir.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(listing["name"], dir_name);
        let entries = listing["entries"].as_array().unwrap();
        let names: Vec<&str> = entries
            .iter()
            .map(|entry| entry["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["Alpha", "zeta", "A.txt", "b.txt"]);
        assert_eq!(entries[0]["is_dir"], true);
        assert_eq!(entries[0]["size"], 0);
        assert_eq!(entries[2]["is_dir"], false);
        assert_eq!(entries[2]["size"], 2);
        assert!(entries[3]["path"].as_str().unwrap().ends_with(r"\b.txt"));
        assert!(entries[3]["modified"].as_u64().unwrap() > 0);
        assert_eq!(listing["truncated"], false);
        assert!(listing["parent"].as_str().is_some());

        // A directory whose parent is the real temp dir returns a display path.
        let parent = fs::canonicalize(dir.parent().unwrap()).unwrap();
        assert_eq!(listing["parent"], display_path(&parent));

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rejects_relative_missing_and_mistyped_paths() {
        assert_eq!(normalize_request_path("").unwrap_err().status, 422);
        assert_eq!(normalize_request_path("relative\\path").unwrap_err().status, 422);
        assert_eq!(normalize_request_path("C:\\bad\0name").unwrap_err().status, 422);
        assert_eq!(normalize_request_path(r"C:\ok").unwrap(), r"C:\ok");

        let dir = temp_dir("mistyped");
        let file = dir.join("note.txt");
        fs::write(&file, b"x").unwrap();

        let missing = dir.join("does-not-exist").to_string_lossy().into_owned();
        assert_eq!(resolve_dir(&missing).unwrap_err().status, 404);
        assert_eq!(resolve_file(&missing).unwrap_err().status, 404);
        assert_eq!(
            resolve_dir(&file.to_string_lossy()).unwrap_err().status,
            400
        );
        assert_eq!(
            resolve_file(&dir.to_string_lossy()).unwrap_err().status,
            400
        );
        // Traversal is resolved, then rejected because the target is a file.
        let traversal = dir.join("..").join(dir.file_name().unwrap()).join("note.txt");
        assert!(resolve_file(&traversal.to_string_lossy()).is_ok());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deletes_files_and_folders_with_dry_run_support() {
        let dir = temp_dir("delete");
        let file = dir.join("a.txt");
        fs::write(&file, b"data").unwrap();
        let folder = dir.join("nested");
        fs::create_dir_all(folder.join("deep")).unwrap();
        fs::write(folder.join("deep").join("b.txt"), b"nested").unwrap();

        let dry = delete_path(&file.to_string_lossy(), true).unwrap();
        assert_eq!(dry["dry_run"], true);
        assert_eq!(dry["kind"], "file");
        assert!(file.exists(), "dry run must not delete");

        let removed = delete_path(&file.to_string_lossy(), false).unwrap();
        assert_eq!(removed["ok"], true);
        assert_eq!(removed["kind"], "file");
        assert!(!file.exists());

        let dry_folder = delete_path(&folder.to_string_lossy(), true).unwrap();
        assert_eq!(dry_folder["kind"], "dir");
        assert!(folder.exists(), "dry run must not delete a folder");

        let removed_folder = delete_path(&folder.to_string_lossy(), false).unwrap();
        assert_eq!(removed_folder["kind"], "dir");
        assert!(!folder.exists());

        // Drive roots are never deletable, even in dry-run mode.
        let err = delete_path(r"C:\", true).unwrap_err();
        assert_eq!(err.status, 400);
        assert!(err.detail.contains("drive root"));

        fs::remove_dir_all(&dir).unwrap();
    }
}
