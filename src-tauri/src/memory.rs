//! Markdown Memory (spec §5.4): plain files in `<app_data>/memory/`.

use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

const TEMPLATES: [(&str, &str); 5] = [
    ("profile.md", include_str!("../../memory-template/profile.md")),
    ("persona.md", include_str!("../../memory-template/persona.md")),
    ("long_term.md", include_str!("../../memory-template/long_term.md")),
    ("notes.md", include_str!("../../memory-template/notes.md")),
    ("buffer.md", include_str!("../../memory-template/buffer.md")),
];

/// Short-term memory: conversation summaries Hina writes herself.
pub const BUFFER: &str = "buffer.md";
/// Past this size the oldest summaries move to `summaries/YYYY-MM.md`.
pub const BUFFER_MAX_CHARS: usize = 6000;

pub fn ensure(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir.join("summaries"))?;
    for (name, body) in TEMPLATES {
        let p = dir.join(name);
        if !p.exists() {
            std::fs::write(p, body)?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub name: String,
    pub gender: String,
    /// `YYYY-MM-DD` (year may be 0000 if unknown).
    pub birthday: String,
    /// How Hina should address the user, e.g. "Boss / anh".
    pub address: String,
}

impl Profile {
    pub fn birthday_md(&self) -> Option<(u32, u32)> {
        let d = NaiveDate::parse_from_str(self.birthday.trim(), "%Y-%m-%d").ok()?;
        use chrono::Datelike;
        Some((d.month(), d.day()))
    }
}

fn kv_line(line: &str) -> Option<(String, String)> {
    let rest = line.trim().strip_prefix("- ")?;
    let (k, v) = rest.split_once(':')?;
    Some((k.trim().to_lowercase(), v.trim().to_string()))
}

pub fn read_profile(dir: &Path) -> Profile {
    let text = std::fs::read_to_string(dir.join("profile.md")).unwrap_or_default();
    let mut p = Profile::default();
    for (k, v) in text.lines().filter_map(kv_line) {
        match k.as_str() {
            "name" => p.name = v,
            "gender" => p.gender = v,
            "birthday" => p.birthday = v,
            "address" => p.address = v,
            _ => {}
        }
    }
    p
}

/// Rewrite the known keys in place, keeping any other content the user added.
pub fn write_profile(dir: &Path, p: &Profile) -> std::io::Result<()> {
    let path = dir.join("profile.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| TEMPLATES[0].1.to_string());
    let clean = |s: &str| s.replace(['\n', '\r'], " ");
    let values = [
        ("name", clean(&p.name)),
        ("gender", clean(&p.gender)),
        ("birthday", clean(&p.birthday)),
        ("address", clean(&p.address)),
    ];
    let mut seen = [false; 4];
    let mut out: Vec<String> = text
        .lines()
        .map(|line| match kv_line(line) {
            Some((k, _)) => match values.iter().position(|(n, _)| *n == k) {
                Some(i) => {
                    seen[i] = true;
                    format!("- {}: {}", values[i].0, values[i].1)
                }
                None => line.to_string(),
            },
            None => line.to_string(),
        })
        .collect();
    for (i, (k, v)) in values.iter().enumerate() {
        if !seen[i] {
            out.push(format!("- {k}: {v}"));
        }
    }
    std::fs::write(path, out.join("\n") + "\n")
}

/// One-time import of V1's `user_profile.md` / `hina_persona.md` (left in the app data dir).
/// Only fills an empty profile; V1 files are renamed `*.v1-imported` afterwards.
pub fn import_v1(data_dir: &Path, dir: &Path) -> std::io::Result<bool> {
    let v1_profile = data_dir.join("user_profile.md");
    let v1_persona = data_dir.join("hina_persona.md");
    let mut imported = false;
    if v1_profile.is_file() && read_profile(dir).name.is_empty() {
        let text = std::fs::read_to_string(&v1_profile)?;
        let mut p = Profile::default();
        for (k, v) in text.lines().filter_map(kv_line) {
            match k.as_str() {
                "tên" | "name" => p.name = v,
                "giới tính" | "gender" => p.gender = v,
                "sinh nhật" | "birthday" => p.birthday = v,
                "xưng hô" | "address" => p.address = v,
                _ => {}
            }
        }
        if !p.name.is_empty() {
            write_profile(dir, &p)?;
            imported = true;
        }
        std::fs::rename(&v1_profile, data_dir.join("user_profile.md.v1-imported"))?;
    }
    if v1_persona.is_file() {
        let notes = dir.join("persona.md");
        let current = std::fs::read_to_string(&notes).unwrap_or_default();
        if current == TEMPLATES[1].1 {
            let old = std::fs::read_to_string(&v1_persona)?;
            std::fs::write(&notes, format!("{current}\n## Imported from V1\n\n{old}\n"))?;
            imported = true;
        }
        std::fs::rename(&v1_persona, data_dir.join("hina_persona.md.v1-imported"))?;
    }
    Ok(imported)
}

pub fn read_text(dir: &Path, name: &str, max_chars: usize) -> String {
    let t = std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    // Keep the tail: newest facts matter most.
    let n = t.chars().count();
    if n <= max_chars {
        t
    } else {
        t.chars().skip(n - max_chars).collect()
    }
}

fn append(path: PathBuf, line: &str) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(f, "{line}")
}

pub fn remember_fact(dir: &Path, fact: &str) -> std::io::Result<()> {
    let fact = fact.replace(['\n', '\r'], " ");
    append(dir.join("long_term.md"), &format!("- {}: {}", Local::now().format("%Y-%m-%d"), fact.trim()))
}

pub fn append_note(dir: &Path, text: &str, remind_at: Option<DateTime<Local>>) -> std::io::Result<()> {
    let text = text.replace(['\n', '\r'], " ");
    let mut line = format!("- [{}] {}", Local::now().format("%Y-%m-%d %H:%M"), text.trim());
    if let Some(at) = remind_at {
        line.push_str(&format!(" ⏰ {}", at.format("%Y-%m-%d %H:%M")));
    }
    append(dir.join("notes.md"), &line)
}

/// Add a conversation summary to the buffer, then move old summaries out if it grew too long.
pub fn append_digest(dir: &Path, at: DateTime<Local>, bullets: &str) -> std::io::Result<()> {
    let body = bullets.trim();
    if body.is_empty() {
        return Ok(());
    }
    append(dir.join(BUFFER), &format!("\n## {}\n{body}", at.format("%Y-%m-%d %H:%M")))?;
    rotate_buffer(dir, BUFFER_MAX_CHARS)
}

/// Move the oldest `## date` sections of the buffer to `summaries/YYYY-MM.md` until it is
/// back under half of `max` characters. The intro above the first section stays.
pub fn rotate_buffer(dir: &Path, max: usize) -> std::io::Result<()> {
    let path = dir.join(BUFFER);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if text.chars().count() <= max {
        return Ok(());
    }
    let (intro, rest) = match text.find("\n## ") {
        Some(i) => text.split_at(i + 1),
        None => return Ok(()),
    };
    let mut sections: Vec<&str> = Vec::new();
    let mut start = 0;
    for (i, _) in rest.match_indices("\n## ") {
        sections.push(&rest[start..i + 1]);
        start = i + 1;
    }
    sections.push(&rest[start..]);
    let mut keep_from = 0;
    let total = |from: usize| intro.chars().count() + sections[from..].iter().map(|s| s.chars().count()).sum::<usize>();
    while keep_from + 1 < sections.len() && total(keep_from) > max / 2 {
        keep_from += 1;
    }
    std::fs::create_dir_all(dir.join("summaries"))?;
    for sec in &sections[..keep_from] {
        // "## 2026-12-06 14:30" → summaries/2026-12.md
        let month = sec.get(3..10).filter(|m| m.as_bytes().get(4) == Some(&b'-')).unwrap_or("undated");
        let file = dir.join("summaries").join(format!("{month}.md"));
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
        write!(f, "{}{}", if sec.ends_with('\n') { "" } else { "\n" }, sec)?;
    }
    std::fs::write(&path, format!("{intro}{}", sections[keep_from..].concat()))
}

/// Lines in the memory files that mention any of `words` (lower case), with the file they came from.
pub fn search(dir: &Path, words: &[String], max: usize) -> Vec<(String, String)> {
    let mut files: Vec<PathBuf> = ["long_term.md", BUFFER, "notes.md"].iter().map(|n| dir.join(n)).collect();
    let mut months: Vec<PathBuf> = std::fs::read_dir(dir.join("summaries")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    months.sort();
    months.reverse();
    files.extend(months);
    let mut hits = Vec::new();
    for f in files {
        // Same label on every system ("summaries/2026-11.md", also on Windows).
        let name = f.strip_prefix(dir).unwrap_or(&f).display().to_string().replace('\\', "/");
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        // The heading above a line says when it was written.
        let mut heading = "";
        for line in text.lines() {
            if line.starts_with("## ") {
                heading = line;
                continue;
            }
            let low = line.to_lowercase();
            if !line.trim().is_empty() && words.iter().any(|w| low.contains(w.as_str())) {
                let src = if heading.is_empty() { name.clone() } else { format!("{name} {}", heading.trim_start_matches('#').trim()) };
                hits.push((src, line.trim().to_string()));
                if hits.len() >= max {
                    return hits;
                }
            }
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn profile_roundtrip_keeps_extra_lines() {
        let tmp = tempfile::tempdir().unwrap();
        ensure(tmp.path()).unwrap();
        let path = tmp.path().join("profile.md");
        let mut t = std::fs::read_to_string(&path).unwrap();
        t.push_str("\nLikes coffee.\n");
        std::fs::write(&path, t).unwrap();

        let p = Profile { name: "Alex".into(), gender: "Nam".into(), birthday: "1990-05-17".into(), address: "anh\nX".into() };
        write_profile(tmp.path(), &p).unwrap();
        let back = read_profile(tmp.path());
        assert_eq!(back.name, "Alex");
        assert_eq!(back.address, "anh X");
        assert_eq!(back.birthday_md(), Some((5, 17)));
        assert!(std::fs::read_to_string(&path).unwrap().contains("Likes coffee."));
    }

    #[test]
    fn imports_v1_profile_once() {
        let tmp = tempfile::tempdir().unwrap();
        let mem = tmp.path().join("memory");
        ensure(&mem).unwrap();
        std::fs::write(tmp.path().join("user_profile.md"), "# X\n- Tên: Alex\n- Xưng hô: Boss / anh\n").unwrap();
        std::fs::write(tmp.path().join("hina_persona.md"), "- Giọng văn: ngọt ngào").unwrap();
        assert!(import_v1(tmp.path(), &mem).unwrap());
        let p = read_profile(&mem);
        assert_eq!((p.name.as_str(), p.address.as_str()), ("Alex", "Boss / anh"));
        assert!(std::fs::read_to_string(mem.join("persona.md")).unwrap().contains("ngọt ngào"));
        assert!(!import_v1(tmp.path(), &mem).unwrap(), "second run is a no-op");
    }

    #[test]
    fn tail_truncation() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("x.md"), "abcdef").unwrap();
        assert_eq!(read_text(tmp.path(), "x.md", 3), "def");
    }

    #[test]
    fn buffer_moves_old_summaries_out() {
        let tmp = tempfile::tempdir().unwrap();
        ensure(tmp.path()).unwrap();
        let at = |d: u32| Local.with_ymd_and_hms(2026, 11 + d / 30, 1 + d % 30, 9, 0, 0).unwrap();
        for d in 0..40 {
            append_digest(tmp.path(), at(d), &format!("- talked about topic {d} {}", "x".repeat(200))).unwrap();
        }
        let buf = std::fs::read_to_string(tmp.path().join(BUFFER)).unwrap();
        assert!(buf.chars().count() <= BUFFER_MAX_CHARS);
        assert!(buf.starts_with("# Recent memory"), "intro kept");
        assert!(buf.contains("topic 39"), "newest kept");
        let nov = std::fs::read_to_string(tmp.path().join("summaries/2026-11.md")).unwrap();
        assert!(nov.contains("## 2026-11-01 09:00\n- talked about topic 0 "));
        // Nothing lost: every topic is in the buffer or a month file.
        let all = format!("{buf}{nov}{}", std::fs::read_to_string(tmp.path().join("summaries/2026-12.md")).unwrap_or_default());
        assert!((0..40).all(|d| all.contains(&format!("topic {d} "))));
        let hits = search(tmp.path(), &["topic 0 ".into()], 5);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].0.starts_with("summaries/2026-11.md 2026-11-01"), "{:?}", hits[0]);
    }
}
