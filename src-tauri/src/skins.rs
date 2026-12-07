//! Skin packs: discovery, parsing and validation of `skin.json`.
//!
//! A skin pack is a folder containing `skin.json` plus the images it names.
//! Packs are looked up in two roots, in order (later wins on id clash):
//!   1. bundled:  `<resource_dir>/skins/<id>/`
//!   2. user:     `<app_data_dir>/skins/<id>/`   (plug-and-play drop-in)

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "skin.json";

#[derive(Debug, thiserror::Error)]
pub enum SkinError {
    #[error("skin '{0}' not found")]
    NotFound(String),
    #[error("cannot read {path}: {source}")]
    Io { path: String, source: std::io::Error },
    #[error("invalid skin.json in {path}: {source}")]
    Parse { path: String, source: serde_json::Error },
    #[error("invalid skin '{id}': {reason}")]
    Invalid { id: String, reason: String },
}

impl Serialize for SkinError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

/// `[x, y, w, h]` as fractions (0..=1) of the image.
pub type Rect = [f32; 4];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HitboxSet {
    pub head: Rect,
    pub body: Rect,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hitboxes {
    pub default: HitboxSet,
    #[serde(default)]
    pub per_image: BTreeMap<String, HitboxSet>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StateDef {
    pub images: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Anchor {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkinManifest {
    pub id: String,
    pub name: String,
    #[serde(default = "default_persona")]
    pub persona: String,
    pub base_height: u32,
    #[serde(default = "default_anchor")]
    pub anchor: Anchor,
    pub states: BTreeMap<String, StateDef>,
    pub hitboxes: Hitboxes,
    #[serde(default = "default_fallback")]
    pub fallback: String,
    /// Display height per image relative to a standing pose (default 1.0),
    /// so the character keeps the same head size when sitting or lying down.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scales: BTreeMap<String, f32>,
    /// Frame animations; a state lists an animation by its key like an image.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub animations: BTreeMap<String, Animation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Animation {
    pub frames: Vec<String>,
    #[serde(default = "default_fps")]
    pub fps: f32,
    /// "loop" | "pingpong" | "once"
    #[serde(default = "default_mode")]
    pub mode: String,
}

fn default_fps() -> f32 {
    10.0
}
fn default_mode() -> String {
    "loop".into()
}

fn default_persona() -> String {
    "friendly".into()
}
fn default_anchor() -> Anchor {
    Anchor { x: 0.5, y: 1.0 }
}
fn default_fallback() -> String {
    "idle".into()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedSkin {
    /// Absolute folder path; the frontend turns `dir/<image>` into an asset URL.
    pub dir: String,
    pub manifest: SkinManifest,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkinSummary {
    pub id: String,
    pub name: String,
    pub persona: String,
}

/// Image names must be plain file names: no separators, no `..`, no hidden files.
pub fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', '\0'])
        && Path::new(name).file_name().map(|f| f == name).unwrap_or(false)
}

fn valid_rect(r: &Rect) -> bool {
    r.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        && r[2] > 0.0
        && r[3] > 0.0
        && r[0] + r[2] <= 1.0001
        && r[1] + r[3] <= 1.0001
}

pub fn validate(m: &SkinManifest, dir: &Path) -> Result<(), SkinError> {
    let bad = |reason: String| SkinError::Invalid { id: m.id.clone(), reason };

    if !is_plain_file_name(&m.id) {
        return Err(bad("id must be a plain folder name".into()));
    }
    if m.base_height == 0 {
        return Err(bad("baseHeight must be > 0".into()));
    }
    match m.states.get(&m.fallback) {
        Some(s) if !s.images.is_empty() => {}
        _ => return Err(bad(format!("fallback state '{}' missing or empty", m.fallback))),
    }
    for (key, a) in &m.animations {
        if a.frames.is_empty() || !(1.0..=60.0).contains(&a.fps) || !["loop", "pingpong", "once"].contains(&a.mode.as_str()) {
            return Err(bad(format!("animation '{key}': needs frames, fps 1-60 and mode loop/pingpong/once")));
        }
        for f in &a.frames {
            if !is_plain_file_name(f) || !dir.join(f).is_file() {
                return Err(bad(format!("animation '{key}': frame '{f}' missing or bad name")));
            }
        }
    }
    for (state, def) in &m.states {
        for img in &def.images {
            if m.animations.contains_key(img) {
                continue;
            }
            if !is_plain_file_name(img) {
                return Err(bad(format!("state '{state}': bad image name '{img}'")));
            }
            if !dir.join(img).is_file() {
                return Err(bad(format!("state '{state}': image '{img}' not found")));
            }
        }
    }
    for (img, scale) in &m.scales {
        if !(0.1..=2.0).contains(scale) || !m.states.values().any(|s| s.images.contains(img)) {
            return Err(bad(format!("scale for '{img}' invalid or image unused")));
        }
    }
    let sets = std::iter::once(("default", &m.hitboxes.default))
        .chain(m.hitboxes.per_image.iter().map(|(k, v)| (k.as_str(), v)));
    for (name, set) in sets {
        if !valid_rect(&set.head) || !valid_rect(&set.body) {
            return Err(bad(format!("hitbox '{name}' out of range")));
        }
    }
    Ok(())
}

pub fn read_skin(dir: &Path) -> Result<SkinManifest, SkinError> {
    let path = dir.join(MANIFEST);
    let text = std::fs::read_to_string(&path).map_err(|source| SkinError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let m: SkinManifest = serde_json::from_str(&text).map_err(|source| SkinError::Parse {
        path: path.display().to_string(),
        source,
    })?;
    validate(&m, dir)?;
    Ok(m)
}

/// All valid skins across roots; later roots override earlier ones by id.
/// Invalid packs are skipped (and logged) so one broken drop-in can't break the app.
pub fn discover(roots: &[PathBuf]) -> BTreeMap<String, PathBuf> {
    let mut found = BTreeMap::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else { continue };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.join(MANIFEST).is_file() {
                continue;
            }
            match read_skin(&dir) {
                Ok(m) if Some(m.id.as_str()) == dir.file_name().and_then(|f| f.to_str()) => {
                    found.insert(m.id, dir);
                }
                Ok(m) => eprintln!("[skins] skip {}: id '{}' != folder name", dir.display(), m.id),
                Err(e) => eprintln!("[skins] skip {}: {e}", dir.display()),
            }
        }
    }
    found
}

pub fn load(roots: &[PathBuf], id: &str) -> Result<LoadedSkin, SkinError> {
    let dir = discover(roots)
        .remove(id)
        .ok_or_else(|| SkinError::NotFound(id.to_string()))?;
    let manifest = read_skin(&dir)?;
    Ok(LoadedSkin { dir: dir.display().to_string(), manifest })
}

pub fn list(roots: &[PathBuf]) -> Vec<SkinSummary> {
    discover(roots)
        .values()
        .filter_map(|dir| read_skin(dir).ok())
        .map(|m| SkinSummary { id: m.id, name: m.name, persona: m.persona })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_pack(root: &Path, id: &str, json: &str, images: &[&str]) -> PathBuf {
        let dir = root.join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(MANIFEST), json).unwrap();
        for img in images {
            fs::write(dir.join(img), b"x").unwrap();
        }
        dir
    }

    fn manifest(id: &str, image: &str) -> String {
        format!(
            r#"{{"id":"{id}","name":"T","baseHeight":768,
                "states":{{"idle":{{"images":["{image}"],"motion":"breathe"}}}},
                "hitboxes":{{"default":{{"head":[0.1,0.0,0.8,0.4],"body":[0.1,0.4,0.8,0.6]}}}}}}"#
        )
    }

    #[test]
    fn loads_valid_pack_with_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        write_pack(tmp.path(), "maid", &manifest("maid", "idle.webp"), &["idle.webp"]);
        let s = load(&[tmp.path().into()], "maid").unwrap();
        assert_eq!(s.manifest.fallback, "idle");
        assert_eq!(s.manifest.persona, "friendly");
        assert_eq!(s.manifest.anchor, Anchor { x: 0.5, y: 1.0 });
    }

    #[test]
    fn animations_validate_frames() {
        let tmp = tempfile::tempdir().unwrap();
        let json = manifest("m", "anim_idle").replace(
            r#""hitboxes""#,
            r#""animations":{"anim_idle":{"frames":["f0.webp","f1.webp"],"fps":8,"mode":"pingpong"}},"hitboxes""#,
        );
        let dir = write_pack(tmp.path(), "m", &json, &["f0.webp", "f1.webp"]);
        let m = read_skin(&dir).unwrap();
        assert_eq!(m.animations["anim_idle"].frames.len(), 2);

        fs::remove_file(dir.join("f1.webp")).unwrap();
        assert!(read_skin(&dir).is_err());
        let bad = json.replace("f1.webp", "../f1.webp");
        let dir = write_pack(tmp.path(), "n", &bad.replace(r#""id":"m""#, r#""id":"n""#), &["f0.webp"]);
        assert!(read_skin(&dir).is_err());
    }

    #[test]
    fn rejects_path_traversal_image() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("secret.webp"), b"x").unwrap();
        let dir = write_pack(tmp.path(), "evil", &manifest("evil", "../secret.webp"), &[]);
        assert!(matches!(read_skin(&dir), Err(SkinError::Invalid { .. })));
        assert!(load(&[tmp.path().into()], "evil").is_err());
    }

    #[test]
    fn rejects_missing_image_and_bad_hitbox() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = write_pack(tmp.path(), "a", &manifest("a", "gone.webp"), &[]);
        assert!(read_skin(&dir).is_err());

        let json = manifest("b", "i.webp").replace("[0.1,0.4,0.8,0.6]", "[0.5,0.5,0.8,0.6]");
        let dir = write_pack(tmp.path(), "b", &json, &["i.webp"]);
        assert!(read_skin(&dir).is_err());
    }

    #[test]
    fn user_root_overrides_bundled_and_mismatched_id_skipped() {
        let bundled = tempfile::tempdir().unwrap();
        let user = tempfile::tempdir().unwrap();
        write_pack(bundled.path(), "maid", &manifest("maid", "a.webp"), &["a.webp"]);
        let user_dir = write_pack(user.path(), "maid", &manifest("maid", "b.webp"), &["b.webp"]);
        write_pack(user.path(), "wrong", &manifest("other", "c.webp"), &["c.webp"]);

        let found = discover(&[bundled.path().into(), user.path().into()]);
        assert_eq!(found.get("maid"), Some(&user_dir));
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn plain_file_name_rules() {
        assert!(is_plain_file_name("idle_a.webp"));
        for bad in ["", "..", ".hidden", "a/b.webp", "a\\b.webp", "/abs.webp"] {
            assert!(!is_plain_file_name(bad), "{bad}");
        }
    }
}
