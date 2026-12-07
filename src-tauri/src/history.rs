//! Chat log: every message shown in the chat box, one JSON line each, in
//! `<app_data>/chat/YYYY-MM-DD.jsonl`. The chat box scrolls back through it, Hina picks the
//! conversation up again after a restart, and old days can be deleted automatically.

use crate::llm::Msg;
use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    /// "user" | "assistant" | "divider" (🧹 started a new conversation) | "error" (a reply that failed)
    pub role: String,
    pub text: String,
    pub at: DateTime<Local>,
    /// For errors: "offline", "config", "auth", "permission", "file", "provider"…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

impl Entry {
    pub fn new(role: &str, text: &str) -> Self {
        Self { role: role.into(), text: text.into(), at: Local::now(), kind: None }
    }
}

pub fn dir(data: &Path) -> PathBuf {
    data.join("chat")
}

pub fn append(data: &Path, e: &Entry) -> std::io::Result<()> {
    let d = dir(data);
    std::fs::create_dir_all(&d)?;
    let path = d.join(format!("{}.jsonl", e.at.format("%Y-%m-%d")));
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(f, "{}", serde_json::to_string(e).unwrap_or_default())
}

/// Day files, oldest first.
fn days(data: &Path) -> Vec<(NaiveDate, PathBuf)> {
    let mut v: Vec<(NaiveDate, PathBuf)> = std::fs::read_dir(dir(data))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let stem = p.file_stem()?.to_str()?.to_string();
            (p.extension()? == "jsonl").then_some(())?;
            Some((NaiveDate::parse_from_str(&stem, "%Y-%m-%d").ok()?, p))
        })
        .collect();
    v.sort();
    v
}

fn read_day(path: &Path) -> Vec<Entry> {
    let Ok(f) = std::fs::File::open(path) else { return Vec::new() };
    std::io::BufReader::new(f).lines().map_while(Result::ok).filter_map(|l| serde_json::from_str(&l).ok()).collect()
}

/// The newest `limit` entries, oldest first, and whether older ones exist.
pub fn latest(data: &Path, limit: usize) -> (Vec<Entry>, bool) {
    let mut out: Vec<Entry> = Vec::new();
    let mut more = false;
    for (_, p) in days(data).into_iter().rev() {
        if out.len() >= limit {
            more = true;
            break;
        }
        let mut day = read_day(&p);
        day.extend(out);
        out = day;
    }
    if out.len() > limit {
        more = true;
        out.drain(..out.len() - limit);
    }
    (out, more)
}

/// The conversation since the last 🧹, as model messages (at most `max`, starting with the user).
pub fn resume(data: &Path, max: usize) -> Vec<Msg> {
    let (entries, _) = latest(data, max);
    let start = entries.iter().rposition(|e| e.role == "divider").map_or(0, |i| i + 1);
    let mut msgs: Vec<Msg> = entries[start..]
        .iter()
        .filter(|e| e.role == "user" || e.role == "assistant")
        .map(|e| if e.role == "user" { Msg::user(e.text.clone()) } else { Msg::assistant(e.text.clone()) })
        .collect();
    while msgs.first().is_some_and(|m| m.role != "user") {
        msgs.remove(0);
    }
    msgs
}

/// Lines of the log that mention `words`, newest first.
pub fn search(data: &Path, words: &[String], max: usize) -> Vec<Entry> {
    let mut hits = Vec::new();
    for (_, p) in days(data).into_iter().rev() {
        for e in read_day(&p).into_iter().rev() {
            let low = e.text.to_lowercase();
            if (e.role == "user" || e.role == "assistant") && words.iter().any(|w| low.contains(w.as_str())) {
                hits.push(e);
                if hits.len() >= max {
                    return hits;
                }
            }
        }
    }
    hits
}

/// Delete day files older than `keep_days` (0 = keep everything). Returns how many went.
pub fn prune(data: &Path, keep_days: u32, today: NaiveDate) -> usize {
    if keep_days == 0 {
        return 0;
    }
    let cutoff = today - chrono::Duration::days(keep_days as i64);
    days(data).into_iter().filter(|(d, _)| *d < cutoff).filter(|(_, p)| std::fs::remove_file(p).is_ok()).count()
}

/// All day files (for "delete chat history", which moves them to the Trash).
pub fn files(data: &Path) -> Vec<PathBuf> {
    days(data).into_iter().map(|(_, p)| p).collect()
}

pub fn folder_size(path: &Path) -> u64 {
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => folder_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(d: u32, h: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, d, h, 0, 0).unwrap()
    }

    fn log(data: &Path, role: &str, text: &str, when: DateTime<Local>) {
        append(data, &Entry { role: role.into(), text: text.into(), at: when, kind: None }).unwrap();
    }

    #[test]
    fn pages_back_through_days() {
        let tmp = tempfile::tempdir().unwrap();
        for d in 1..=3 {
            log(tmp.path(), "user", &format!("q{d}"), at(d, 9));
            log(tmp.path(), "assistant", &format!("a{d}"), at(d, 10));
        }
        let (last, more) = latest(tmp.path(), 3);
        assert_eq!(last.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["a2", "q3", "a3"]);
        assert!(more);
        let (all, more) = latest(tmp.path(), 50);
        assert_eq!(all.len(), 6);
        assert!(!more);
    }

    #[test]
    fn resumes_after_the_last_divider() {
        let tmp = tempfile::tempdir().unwrap();
        log(tmp.path(), "user", "old", at(1, 9));
        log(tmp.path(), "divider", "", at(1, 10));
        log(tmp.path(), "assistant", "hello", at(1, 11));
        log(tmp.path(), "user", "new", at(1, 12));
        log(tmp.path(), "error", "provider error 503", at(1, 12));
        log(tmp.path(), "assistant", "ok", at(1, 13));
        let m = resume(tmp.path(), 12);
        assert_eq!(m.iter().map(|m| m.content.as_str()).collect::<Vec<_>>(), ["new", "ok"]);
    }

    #[test]
    fn prunes_old_days_and_searches() {
        let tmp = tempfile::tempdir().unwrap();
        log(tmp.path(), "user", "Coffee beans", at(1, 9));
        log(tmp.path(), "user", "tea", at(5, 9));
        assert_eq!(search(tmp.path(), &["coffee".into()], 10).len(), 1);
        let today = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        assert_eq!(prune(tmp.path(), 0, today), 0);
        assert_eq!(prune(tmp.path(), 3, today), 1);
        assert_eq!(files(tmp.path()).len(), 1);
        assert!(folder_size(&dir(tmp.path())) > 0);
    }
}
