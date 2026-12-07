//! File operations behind `fs_guard` (spec §5.2, §6.2).
//!
//! * Organize = plan (preview) → user applies → every move logged → Undo.
//! * Deletion = request (preview with exact names) → user confirms → system Trash.
//!   Nothing here deletes on its own.

use crate::fs_guard::{Guard, GuardError};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_DOC_BYTES: u64 = 25 * 1024 * 1024;
/// PDFs are often big because of pictures; only their text is read.
const MAX_PDF_BYTES: u64 = 300 * 1024 * 1024;
pub const MAX_DOC_CHARS: usize = 60_000;

static COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn new_id(prefix: &str) -> String {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    format!("{prefix}-{}-{n}", chrono::Local::now().format("%Y%m%d%H%M%S"))
}

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error(transparent)]
    Guard(#[from] GuardError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

impl Serialize for FileError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

// ---------- documents ----------

pub fn read_document(path: &Path) -> Result<String, FileError> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err(FileError::Other("not a file".into()));
    }
    let is_pdf = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    let max = if is_pdf { MAX_PDF_BYTES } else { MAX_DOC_BYTES };
    if meta.len() > max {
        return Err(FileError::Other(format!("file is larger than {} MB", max / 1024 / 1024)));
    }
    let text = crate::docs::extract(path).map_err(FileError::Other)?;
    let text = text.trim();
    if text.is_empty() {
        return Err(FileError::Other("no text found (a scanned PDF or a picture-only file?)".into()));
    }
    Ok(text.chars().take(MAX_DOC_CHARS).collect())
}

// ---------- listing ----------

#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub bytes: u64,
}

pub fn list_folder(guard: &Guard, path: &Path) -> Result<Vec<Entry>, FileError> {
    let dir = guard.check(path)?;
    let mut out: Vec<Entry> = std::fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some(Entry { name: e.file_name().to_string_lossy().into(), is_dir: m.is_dir(), bytes: m.len() })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.truncate(500);
    Ok(out)
}

// ---------- organize ----------

pub fn category(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "heic" | "tiff" | "psd" => "Images",
        "pdf" | "doc" | "docx" | "odt" | "txt" | "md" | "rtf" | "xls" | "xlsx" | "ods" | "csv" | "ppt" | "pptx"
        | "odp" | "epub" => "Documents",
        "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "7z" | "rar" | "zst" => "Archives",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" => "Audio",
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => "Video",
        "deb" | "appimage" | "rpm" | "flatpakref" | "run" | "sh" | "exe" | "msi" => "Installers",
        "rs" | "py" | "js" | "ts" | "tsx" | "c" | "cpp" | "h" | "java" | "go" | "json" | "yaml" | "yml" | "toml"
        | "html" | "css" | "ipynb" => "Code",
        _ => "Others",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizePlan {
    pub id: String,
    pub folder: PathBuf,
    pub moves: Vec<Move>,
    /// (category, count) for the preview.
    pub summary: Vec<(String, usize)>,
}

/// Unique target name: `a.txt` → `a (1).txt` if taken.
fn free_target(dir: &Path, name: &str, taken: &[PathBuf]) -> PathBuf {
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let ext = p.extension().and_then(|e| e.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    let mut candidate = dir.join(name);
    let mut i = 1;
    while candidate.exists() || taken.contains(&candidate) {
        candidate = dir.join(format!("{stem} ({i}){ext}"));
        i += 1;
    }
    candidate
}

/// Plan moving the folder's top-level files into category subfolders.
pub fn plan_organize(guard: &Guard, folder: &Path) -> Result<OrganizePlan, FileError> {
    let folder = guard.check(folder)?;
    if !folder.is_dir() {
        return Err(FileError::Other("not a folder".into()));
    }
    let mut moves: Vec<Move> = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(&folder)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        let name = e.file_name().to_string_lossy().to_string();
        if !meta.is_file() || name.starts_with('.') {
            continue;
        }
        let cat = category(&path);
        let taken: Vec<PathBuf> = moves.iter().map(|m| m.to.clone()).collect();
        let to = free_target(&folder.join(cat), &name, &taken);
        guard.check(&path)?;
        moves.push(Move { from: path, to });
    }
    let mut summary: Vec<(String, usize)> = Vec::new();
    for m in &moves {
        let cat = m.to.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        match summary.iter_mut().find(|(c, _)| *c == cat) {
            Some((_, n)) => *n += 1,
            None => summary.push((cat, 1)),
        }
    }
    Ok(OrganizePlan { id: new_id("plan"), folder, moves, summary })
}

#[derive(Debug, Serialize, Deserialize)]
struct LogLine {
    batch: String,
    from: PathBuf,
    to: PathBuf,
    #[serde(default)]
    undone: bool,
}

fn log_path(data_dir: &Path) -> PathBuf {
    data_dir.join("ops_log.jsonl")
}

/// Apply a plan; re-validates every path. Returns (batch id, moved count).
pub fn apply_plan(guard: &Guard, data_dir: &Path, plan: &OrganizePlan) -> Result<(String, usize), FileError> {
    let batch = new_id("batch");
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(log_path(data_dir))?;
    let mut moved = 0;
    for m in &plan.moves {
        let from = guard.check(&m.from)?;
        if let Some(parent) = m.to.parent() {
            guard.check(parent)?;
            std::fs::create_dir_all(parent)?;
        }
        let to = guard.check(&m.to)?;
        if to.exists() || !from.is_file() {
            continue;
        }
        std::fs::rename(&from, &to)?;
        let line = LogLine { batch: batch.clone(), from, to, undone: false };
        writeln!(log, "{}", serde_json::to_string(&line).map_err(|e| FileError::Other(e.to_string()))?)?;
        moved += 1;
    }
    Ok((batch, moved))
}

fn read_log(data_dir: &Path) -> Vec<LogLine> {
    std::fs::read_to_string(log_path(data_dir))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

pub fn last_batch(data_dir: &Path) -> Option<String> {
    read_log(data_dir).into_iter().rev().find(|l| !l.undone).map(|l| l.batch)
}

/// Reverse a batch (latest move first). Returns how many files were restored.
pub fn undo_batch(guard: &Guard, data_dir: &Path, batch: &str) -> Result<usize, FileError> {
    let mut lines = read_log(data_dir);
    let mut restored = 0;
    for l in lines.iter_mut().rev().filter(|l| l.batch == batch && !l.undone) {
        let (Ok(to), Ok(from)) = (guard.check(&l.to), guard.check(&l.from)) else { continue };
        if to.exists() && !from.exists() {
            std::fs::rename(&to, &from)?;
            restored += 1;
            // Remove the category folder if we emptied it.
            if let Some(dir) = to.parent() {
                let _ = std::fs::remove_dir(dir);
            }
        }
        l.undone = true;
    }
    let body: String = lines.iter().filter_map(|l| serde_json::to_string(l).ok()).map(|s| s + "\n").collect();
    std::fs::write(log_path(data_dir), body)?;
    Ok(restored)
}

// ---------- deletion (human in the loop) ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDelete {
    pub token: String,
    pub paths: Vec<PathBuf>,
    pub names: Vec<String>,
    pub total_bytes: u64,
}

pub fn request_delete(guard: &Guard, paths: &[PathBuf]) -> Result<PendingDelete, FileError> {
    if paths.is_empty() {
        return Err(FileError::Other("nothing to delete".into()));
    }
    let mut checked = Vec::new();
    for p in paths {
        let c = guard.check(p)?;
        std::fs::symlink_metadata(&c)?;
        checked.push(c);
    }
    checked.sort();
    checked.dedup();
    let total = checked.iter().filter_map(|c| std::fs::symlink_metadata(c).ok()).map(|m| m.len()).sum();
    let names = checked.iter().map(|p| p.display().to_string()).collect();
    Ok(PendingDelete { token: new_id("del"), paths: checked, names, total_bytes: total })
}

/// Only called after the user clicked Confirm. Moves to the system Trash.
pub fn confirm_delete(guard: &Guard, pending: &PendingDelete) -> Result<usize, FileError> {
    let mut ok = Vec::new();
    for p in &pending.paths {
        ok.push(guard.check(p)?);
    }
    trash::delete_all(&ok).map_err(|e| FileError::Other(e.to_string()))?;
    Ok(ok.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn setup() -> (tempfile::TempDir, Guard, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let data = home.join(".local/share/hina");
        let ws = home.join("Downloads");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&ws).unwrap();
        let g = Guard::new(2, &data, &home, std::slice::from_ref(&ws));
        (tmp, g, data, ws)
    }

    #[test]
    fn organize_apply_undo_roundtrip() {
        let (_t, g, data, ws) = setup();
        for f in ["a.pdf", "b.png", "c.zip", "d.weird", ".hidden"] {
            fs::write(ws.join(f), f).unwrap();
        }
        fs::create_dir_all(ws.join("Images")).unwrap();
        fs::write(ws.join("Images/b.png"), "existing").unwrap();

        let plan = plan_organize(&g, &ws).unwrap();
        assert_eq!(plan.moves.len(), 4, "hidden file skipped");
        assert!(plan.moves.iter().any(|m| m.to.ends_with("Images/b (1).png")), "no overwrite");

        let (batch, n) = apply_plan(&g, &data, &plan).unwrap();
        assert_eq!(n, 4);
        assert!(ws.join("Documents/a.pdf").exists() && !ws.join("a.pdf").exists());
        assert_eq!(last_batch(&data).as_deref(), Some(batch.as_str()));

        assert_eq!(undo_batch(&g, &data, &batch).unwrap(), 4);
        for f in ["a.pdf", "b.png", "c.zip", "d.weird"] {
            assert!(ws.join(f).exists(), "{f} restored");
        }
        assert_eq!(fs::read_to_string(ws.join("Images/b.png")).unwrap(), "existing");
        assert_eq!(last_batch(&data), None);
    }

    #[test]
    fn organize_outside_scope_fails() {
        let (t, g, _data, _ws) = setup();
        let other = t.path().join("home/Docs");
        fs::create_dir_all(&other).unwrap();
        assert!(plan_organize(&g, &other).is_err());
    }

    #[test]
    fn delete_request_lists_exact_files() {
        let (_t, g, _data, ws) = setup();
        fs::write(ws.join("x.txt"), "12345").unwrap();
        let p = request_delete(&g, &[ws.join("x.txt"), ws.join("x.txt")]).unwrap();
        assert_eq!(p.paths.len(), 1);
        assert_eq!(p.total_bytes, 5);
        assert!(request_delete(&g, &[PathBuf::from("/etc/hosts")]).is_err());
    }

    #[test]
    fn read_text_document() {
        let (_t, _g, _data, ws) = setup();
        fs::write(ws.join("n.md"), "  hello  ").unwrap();
        assert_eq!(read_document(&ws.join("n.md")).unwrap(), "hello");
        fs::write(ws.join("n.bin"), [0u8, 159, 146, 150, 0]).unwrap();
        assert!(read_document(&ws.join("n.bin")).is_err());
    }
}
