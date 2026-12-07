//! The only gate between agent tools and the filesystem (spec §6).
//!
//! * Tier 1: app data dir only.  Tier 2: + user-picked folders.  Tier 3: + $HOME.
//! * Hard blacklist applies at every tier (and to dropped files).
//! * Paths are canonicalized first, so `..` and symlinks can't escape a root.

use std::path::{Component, Path, PathBuf};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum GuardError {
    #[error("path is not absolute: {0}")]
    NotAbsolute(String),
    #[error("path does not exist: {0}")]
    Missing(String),
    #[error("access to {0} is blocked for safety")]
    Blacklisted(String),
    #[error("{0} is outside the folders Hina may access (check Settings → Permissions)")]
    OutsideScope(String),
}

#[derive(Debug, Clone)]
pub struct Guard {
    roots: Vec<PathBuf>,
    blacklist: Vec<PathBuf>,
}

pub fn blacklist_for(home: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = [".ssh", ".config", ".dsh", ".gnupg", ".local/share/keyrings", ".password-store"]
        .iter()
        .map(|p| home.join(p))
        .collect();
    v.extend(["/etc", "/root", "/boot", "/proc", "/sys", "/dev"].map(PathBuf::from));
    // Keychains, browser profiles (saved passwords, cookies) and system folders on macOS / Windows.
    #[cfg(target_os = "macos")]
    {
        let user = ["Library/Keychains", "Library/Cookies", "Library/Safari", "Library/Application Support/Google",
            "Library/Application Support/Firefox", "Library/Application Support/Microsoft Edge"];
        v.extend(user.iter().map(|p| home.join(p)));
        v.extend(["/System", "/private/etc", "/private/var/root", "/Library/Keychains"].map(PathBuf::from));
    }
    #[cfg(windows)]
    {
        let user = [r"AppData\Roaming\Microsoft", r"AppData\Local\Microsoft", r"AppData\Local\Google",
            r"AppData\Roaming\Mozilla", r"AppData\Local\Packages"];
        v.extend(user.iter().map(|p| home.join(p)));
        v.push(std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")));
    }
    v
}

/// Canonicalize, tolerating a non-existent final component (for move targets).
fn canonical(path: &Path) -> Result<PathBuf, GuardError> {
    if !path.is_absolute() {
        return Err(GuardError::NotAbsolute(path.display().to_string()));
    }
    if path.components().any(|c| c == Component::ParentDir) && !path.exists() {
        return Err(GuardError::Missing(path.display().to_string()));
    }
    match path.canonicalize() {
        Ok(p) => Ok(p),
        Err(_) => {
            let parent = path.parent().ok_or_else(|| GuardError::Missing(path.display().to_string()))?;
            let name = path.file_name().ok_or_else(|| GuardError::Missing(path.display().to_string()))?;
            let parent = parent
                .canonicalize()
                .map_err(|_| GuardError::Missing(path.display().to_string()))?;
            Ok(parent.join(name))
        }
    }
}

fn canon_or_self(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

impl Guard {
    pub fn new(tier: u8, app_data: &Path, home: &Path, workspace: &[PathBuf]) -> Self {
        let mut roots = vec![app_data.to_path_buf()];
        if tier >= 2 {
            roots.extend(workspace.iter().cloned());
        }
        if tier >= 3 {
            roots.push(home.to_path_buf());
        }
        Self {
            roots: roots.iter().map(|r| canon_or_self(r)).collect(),
            blacklist: blacklist_for(home).iter().map(|b| canon_or_self(b)).collect(),
        }
    }

    fn check_blacklist(&self, p: &Path) -> Result<(), GuardError> {
        if self.blacklist.iter().any(|b| p.starts_with(b)) {
            return Err(GuardError::Blacklisted(p.display().to_string()));
        }
        Ok(())
    }

    /// Path is inside an allowed root and not blacklisted. Returns the canonical path.
    pub fn check(&self, path: &Path) -> Result<PathBuf, GuardError> {
        let p = canonical(path)?;
        self.check_blacklist(&p)?;
        if !self.roots.iter().any(|r| p.starts_with(r)) {
            return Err(GuardError::OutsideScope(p.display().to_string()));
        }
        Ok(p)
    }

    /// Read-only access to a file the user explicitly dropped on Hina:
    /// any scope, but the blacklist still applies.
    pub fn check_dropped(&self, path: &Path) -> Result<PathBuf, GuardError> {
        let p = canonical(path)?;
        self.check_blacklist(&p)?;
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Env {
        _tmp: tempfile::TempDir,
        home: PathBuf,
        data: PathBuf,
        ws: PathBuf,
    }

    fn env() -> Env {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let data = home.join(".local/share/hina");
        let ws = home.join("Downloads");
        for d in [&data, &ws, &home.join(".ssh"), &home.join("Docs")] {
            fs::create_dir_all(d).unwrap();
        }
        fs::write(home.join(".ssh/id_rsa"), "k").unwrap();
        fs::write(ws.join("a.txt"), "a").unwrap();
        fs::write(home.join("Docs/b.txt"), "b").unwrap();
        Env { _tmp: tmp, home, data, ws }
    }

    #[test]
    fn tier1_only_app_data() {
        let e = env();
        let g = Guard::new(1, &e.data, &e.home, std::slice::from_ref(&e.ws));
        assert!(g.check(&e.data.join("notes.md")).is_ok());
        assert!(matches!(g.check(&e.ws.join("a.txt")), Err(GuardError::OutsideScope(_))));
    }

    #[test]
    fn tier2_workspace_but_not_home() {
        let e = env();
        let g = Guard::new(2, &e.data, &e.home, std::slice::from_ref(&e.ws));
        assert!(g.check(&e.ws.join("a.txt")).is_ok());
        assert!(g.check(&e.ws.join("new-dir")).is_ok(), "non-existent target inside root");
        assert!(g.check(&e.home.join("Docs/b.txt")).is_err());
    }

    #[test]
    #[cfg(unix)]
    fn traversal_and_symlink_escape_blocked() {
        let e = env();
        let g = Guard::new(2, &e.data, &e.home, std::slice::from_ref(&e.ws));
        assert!(g.check(&e.ws.join("../Docs/b.txt")).is_err());
        std::os::unix::fs::symlink(e.home.join("Docs"), e.ws.join("link")).unwrap();
        assert!(g.check(&e.ws.join("link/b.txt")).is_err());
    }

    #[test]
    fn blacklist_wins_even_at_tier3_and_for_drops() {
        let e = env();
        let g = Guard::new(3, &e.data, &e.home, &[]);
        assert!(g.check(&e.home.join("Docs/b.txt")).is_ok());
        assert!(matches!(g.check(&e.home.join(".ssh/id_rsa")), Err(GuardError::Blacklisted(_))));
        assert!(g.check_dropped(&e.home.join(".ssh/id_rsa")).is_err());
        assert!(g.check(Path::new("/etc/passwd")).is_err());
        assert!(g.check_dropped(&e.home.join("Docs/b.txt")).is_ok());
    }

    #[test]
    fn relative_rejected() {
        let e = env();
        let g = Guard::new(3, &e.data, &e.home, &[]);
        assert!(matches!(g.check(Path::new("Docs/b.txt")), Err(GuardError::NotAbsolute(_))));
    }
}
