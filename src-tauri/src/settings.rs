//! Persistent user settings (`<config_dir>/settings.json`).
//!
//! Security-relevant fields (`tier`, `workspaceFolders`, `tier3Acknowledged`) can't be
//! changed through the generic patch command; they have dedicated commands.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const SIZE_MIN: u32 = 100;
pub const SIZE_MAX: u32 = 1000;
pub const LANGUAGES: [&str; 4] = ["vi", "en", "ja", "zh"];
pub const PERSONAS: [&str; 3] = ["friendly", "tsundere", "sloth"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    /// "openai" (any OpenAI-compatible endpoint) or "anthropic".
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub model: String,
    #[serde(default)]
    pub needs_key: bool,
    /// Last model list fetched from the provider (filled automatically).
    #[serde(default)]
    pub models: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: String,
    pub persona: String,
    pub skin: String,
    /// Sprite height in logical px.
    pub size: u32,
    /// Last pet window position (physical px).
    pub position: Option<(i32, i32)>,
    /// Chat box stays open when another window gets focus.
    pub chat_pinned: bool,
    pub dnd: bool,
    pub quiet_hours_enabled: bool,
    pub quiet_start: u8,
    pub quiet_end: u8,
    /// Master switch for health reminders.
    pub reminders: bool,
    pub water_reminder: bool,
    /// Minutes between "drink water" reminders.
    pub water_minutes: u32,
    pub stretch_reminder: bool,
    /// Minutes between "stand up and stretch" reminders.
    pub stretch_minutes: u32,
    /// How long each idle activity lasts, and the rest between activities ("gap"):
    /// key -> [min, max] seconds. Keys are in `IDLE_TIMING_DEFAULTS`.
    pub idle_timing: BTreeMap<String, [u32; 2]>,
    pub providers: Vec<ProviderConfig>,
    pub route_casual: Option<String>,
    pub route_heavy: Option<String>,
    /// Model for each route; `None` = the provider's default model.
    pub route_casual_model: Option<String>,
    pub route_heavy_model: Option<String>,
    /// Chat uses the "deep thinking" route (heavy work, coding).
    pub chat_deep: bool,
    /// Chat box size, logical px.
    pub chat_size: Option<(f64, f64)>,
    /// Text / zoom level for the chat box and Settings (1.0 = 100%).
    pub ui_zoom: f64,
    pub tier: u8,
    pub workspace_folders: Vec<String>,
    pub tier3_acknowledged: bool,
    pub enabled_plugins: Vec<String>,
    pub auto_approve_plugins: Vec<String>,
    /// Hina may search the web and read web pages.
    pub web_access: bool,
    /// Hina was hiding when the app closed: she starts hidden again.
    pub hidden: bool,
    /// Start Hina when the user logs in.
    pub start_at_login: bool,
    /// Global shortcut that opens / closes the chat box, e.g. "Ctrl+Alt+H"; empty = none.
    pub chat_hotkey: String,
    /// More global shortcuts: hide / come out, quick note, countdowns, calendar.
    pub hide_hotkey: String,
    pub note_hotkey: String,
    pub timer_hotkey: String,
    pub task_hotkey: String,
    /// Hide mode: Hina becomes a small icon in a corner of the screen.
    /// Icon size in logical px.
    pub hide_icon_size: u32,
    /// "top-left" | "top-right" | "bottom-left" | "bottom-right"
    pub hide_corner: String,
    /// Icon opacity when the mouse is not over it (0.2–1).
    pub hide_opacity: f64,
    /// When a timer or task time comes while she's hiding: "popup" (she comes out) or "notify".
    pub hidden_alerts: String,
    /// Hina reads today's tasks when she is first opened each day.
    pub agenda_at_start: bool,
    /// …and at this time ("HH:MM") if she is running; `None` = no fixed time.
    pub agenda_time: Option<String>,
    /// Evening review of unfinished tasks at this time ("HH:MM"); null = off.
    pub review_time: Option<String>,
    /// Good morning + a fun fact when Hina is first opened each day…
    pub morning_at_start: bool,
    /// …and at this time ("HH:MM") if she is running; `None` = no fixed time.
    pub morning_time: Option<String>,
    /// Her sleep hours ("HH:MM"): she sleeps, and is sleepy when woken.
    pub sleep_start: String,
    pub sleep_end: String,
    /// Good-night message at this time ("HH:MM"); `None` = off.
    pub night_time: Option<String>,
    /// Built-in task detector in chat: "auto" (when no AI is set up or the AI runs on this
    /// computer), "always", or "off".
    pub task_detect: String,
    /// Look for a new version on GitHub (soon after launch, then daily).
    pub auto_update: bool,
    /// Newest version Hina already told the user about (asked once per version).
    pub update_notified: Option<String>,
    /// Version that last ran, to say "updated to …" once after an update.
    pub last_version: Option<String>,
    /// Delete chat history older than this many days; 0 = keep it all.
    pub history_days: u32,
    /// Hina warns when chat history and memory together pass 90% of this (MB).
    pub storage_limit_mb: u32,
}

pub const REMINDER_MIN_MINUTES: u32 = 5;
pub const REMINDER_MAX_MINUTES: u32 = 240;
pub const IDLE_SECONDS_MIN: u32 = 3;
pub const IDLE_SECONDS_MAX: u32 = 3600;
/// Default [min, max] seconds for each idle activity, and the rest between activities.
pub const IDLE_TIMING_DEFAULTS: [(&str, [u32; 2]); 10] = [
    ("gap", [60, 180]),
    ("idle_play", [10, 10]),
    ("idle_exercise", [10, 20]),
    ("idle_daydream", [10, 20]),
    ("idle_pout", [10, 20]),
    ("idle_snack", [180, 180]),
    ("idle_phone", [60, 180]),
    ("idle_beanbag", [120, 300]),
    ("idle_nap", [300, 900]),
    ("idle_doze", [600, 900]),
];

pub fn default_idle_timing() -> BTreeMap<String, [u32; 2]> {
    IDLE_TIMING_DEFAULTS.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

pub const HIDE_ICON_MIN: u32 = 32;
pub const HIDE_ICON_MAX: u32 = 160;
pub const TASK_DETECT: [&str; 3] = ["auto", "always", "off"];
pub const HIDE_CORNERS: [&str; 4] = ["top-left", "top-right", "bottom-left", "bottom-right"];

pub const STORAGE_MIN_MB: u32 = 10;
pub const STORAGE_MAX_MB: u32 = 100_000;

pub const ZOOM_MIN: f64 = 0.8;
pub const ZOOM_MAX: f64 = 1.6;

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "en".into(),
            persona: "friendly".into(),
            skin: "maid".into(),
            size: 300,
            position: None,
            chat_pinned: false,
            dnd: false,
            quiet_hours_enabled: false,
            quiet_start: 22,
            quiet_end: 7,
            reminders: true,
            water_reminder: true,
            water_minutes: 30,
            stretch_reminder: true,
            stretch_minutes: 45,
            idle_timing: default_idle_timing(),
            providers: default_providers(),
            route_casual: Some("ollama".into()),
            route_heavy: Some("ollama".into()),
            route_casual_model: None,
            route_heavy_model: None,
            chat_deep: false,
            chat_size: None,
            ui_zoom: 1.0,
            tier: 1,
            workspace_folders: Vec::new(),
            tier3_acknowledged: false,
            enabled_plugins: Vec::new(),
            auto_approve_plugins: Vec::new(),
            web_access: true,
            hidden: false,
            start_at_login: false,
            chat_hotkey: "Ctrl+Alt+H".into(),
            hide_hotkey: "Ctrl+Alt+J".into(),
            note_hotkey: "Ctrl+Alt+N".into(),
            timer_hotkey: "Ctrl+Alt+G".into(),
            task_hotkey: "Ctrl+Alt+K".into(),
            hide_icon_size: 96,
            hide_corner: "bottom-right".into(),
            hide_opacity: 0.75,
            hidden_alerts: "popup".into(),
            agenda_at_start: true,
            agenda_time: Some("08:00".into()),
            review_time: Some("17:30".into()),
            morning_at_start: true,
            morning_time: Some("07:00".into()),
            night_time: Some("22:00".into()),
            sleep_start: "22:15".into(),
            sleep_end: "05:00".into(),
            task_detect: "auto".into(),
            auto_update: true,
            update_notified: None,
            last_version: None,
            history_days: 0,
            storage_limit_mb: 200,
        }
    }
}

pub fn default_providers() -> Vec<ProviderConfig> {
    let p = |id: &str, kind: &str, name: &str, url: &str, model: &str, key: bool| ProviderConfig {
        id: id.into(),
        kind: kind.into(),
        name: name.into(),
        base_url: url.into(),
        model: model.into(),
        needs_key: key,
        models: Vec::new(),
    };
    vec![
        p("ollama", "openai", "Ollama (local)", "http://localhost:11434/v1", "llama3.2", false),
        p("gemini", "openai", "Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "gemini-2.5-flash", true),
        p("lmstudio", "openai", "LM Studio (local)", "http://localhost:1234/v1", "local-model", false),
        p("claude", "anthropic", "Claude", "https://api.anthropic.com", "claude-sonnet-5-5", true),
        p("openai", "openai", "OpenAI", "https://api.openai.com/v1", "gpt-4o-mini", true),
        p("deepseek", "openai", "DeepSeek", "https://api.deepseek.com/v1", "deepseek-chat", true),
    ]
}

impl Settings {
    /// Clamp/repair values so the rest of the app can trust them.
    pub fn sanitize(&mut self) {
        self.size = self.size.clamp(SIZE_MIN, SIZE_MAX);
        if !LANGUAGES.contains(&self.language.as_str()) {
            self.language = "en".into();
        }
        if !PERSONAS.contains(&self.persona.as_str()) {
            self.persona = "friendly".into();
        }
        self.quiet_start %= 24;
        self.quiet_end %= 24;
        self.water_minutes = self.water_minutes.clamp(REMINDER_MIN_MINUTES, REMINDER_MAX_MINUTES);
        self.stretch_minutes = self.stretch_minutes.clamp(REMINDER_MIN_MINUTES, REMINDER_MAX_MINUTES);
        // Known keys only; missing ones get their default; min <= max, both in range.
        self.idle_timing = IDLE_TIMING_DEFAULTS
            .iter()
            .map(|(k, default)| {
                let [lo, hi] = self.idle_timing.get(*k).copied().unwrap_or(*default);
                let lo = lo.clamp(IDLE_SECONDS_MIN, IDLE_SECONDS_MAX);
                (k.to_string(), [lo, hi.clamp(lo, IDLE_SECONDS_MAX)])
            })
            .collect();
        if !(1..=3).contains(&self.tier) || (self.tier == 3 && !self.tier3_acknowledged) {
            self.tier = 1;
        }
        self.providers.retain(|p| p.kind == "openai" || p.kind == "anthropic");
        let ids: Vec<&str> = self.providers.iter().map(|p| p.id.as_str()).collect();
        for (route, model) in
            [(&mut self.route_casual, &mut self.route_casual_model), (&mut self.route_heavy, &mut self.route_heavy_model)]
        {
            if route.as_deref().is_some_and(|r| !ids.contains(&r)) {
                *route = None;
            }
            if route.is_none() || model.as_deref().is_some_and(|m| m.trim().is_empty()) {
                *model = None;
            }
        }
        if let Some((w, h)) = self.chat_size {
            self.chat_size = Some((w.clamp(300.0, 1400.0), h.clamp(460.0, 1600.0)));
        }
        self.history_days = self.history_days.min(3650);
        self.hide_icon_size = self.hide_icon_size.clamp(HIDE_ICON_MIN, HIDE_ICON_MAX);
        for k in [&mut self.chat_hotkey, &mut self.hide_hotkey, &mut self.note_hotkey, &mut self.timer_hotkey, &mut self.task_hotkey] {
            *k = k.trim().chars().take(40).collect();
        }
        if !HIDE_CORNERS.contains(&self.hide_corner.as_str()) {
            self.hide_corner = "bottom-right".into();
        }
        if self.hidden_alerts != "notify" {
            self.hidden_alerts = "popup".into();
        }
        self.hide_opacity = if self.hide_opacity.is_finite() { self.hide_opacity.clamp(0.2, 1.0) } else { 0.75 };
        if !TASK_DETECT.contains(&self.task_detect.as_str()) {
            self.task_detect = "auto".into();
        }
        if self.review_time.as_deref().is_some_and(|t| crate::tasks::parse_time(t).is_err()) {
            self.review_time = Some("17:30".into());
        }
        if self.morning_time.as_deref().is_some_and(|t| crate::tasks::parse_time(t).is_err()) {
            self.morning_time = Some("07:00".into());
        }
        if self.night_time.as_deref().is_some_and(|t| crate::tasks::parse_time(t).is_err()) {
            self.night_time = Some("22:00".into());
        }
        if crate::tasks::parse_time(&self.sleep_start).is_err() {
            self.sleep_start = "22:15".into();
        }
        if crate::tasks::parse_time(&self.sleep_end).is_err() {
            self.sleep_end = "05:00".into();
        }
        if self.agenda_time.as_deref().is_some_and(|t| crate::tasks::parse_time(t).is_err()) {
            self.agenda_time = Some("08:00".into());
        }
        self.storage_limit_mb = self.storage_limit_mb.clamp(STORAGE_MIN_MB, STORAGE_MAX_MB);
        self.ui_zoom = if self.ui_zoom.is_finite() { self.ui_zoom.clamp(ZOOM_MIN, ZOOM_MAX) } else { 1.0 };
    }

}

/// Chat-capable models only (no embedding/audio/image/realtime models).
pub fn chat_models(models: &[String]) -> Vec<String> {
    models
        .iter()
        .filter(|m| {
            let l = m.to_lowercase();
            ![
                "embed", "tts", "audio", "image", "whisper", "moderation", "dall-e", "imagen", "veo", "aqa", "learnlm",
                "live", "computer-use", "robotics", "banana", "transcribe", "realtime", "search",
            ]
            .iter()
            .any(|bad| l.contains(bad))
        })
        .cloned()
        .collect()
}

/// Version number in a model id, e.g. gemini-2.5-flash → 2.5, llama3.2:1b → 3.2.
fn model_version(m: &str) -> f64 {
    let re = regex::Regex::new(r"(\d+(?:\.\d+)?)").unwrap();
    re.captures(m).and_then(|c| c[1].parse().ok()).unwrap_or(0.0)
}

/// Pick a sensible model: the newest stable one of the preferred family.
/// `deep` prefers the strongest models (pro / opus / reasoner).
pub fn preferred_model_for(models: &[String], deep: bool) -> Option<String> {
    let usable = chat_models(models);
    let families: &[&str] = if deep {
        &["pro", "opus", "reasoner", "sonnet", "coder", "flash", "chat", "gpt", "qwen", "llama", "gemma"]
    } else {
        &["flash", "sonnet", "chat", "mini", "llama", "qwen", "gemma", "gpt"]
    };
    let rank = |m: &String| {
        let l = m.to_lowercase();
        let unstable = ["preview", "exp", "beta"].iter().any(|w| l.contains(w));
        let lite = l.contains("lite") || l.contains("nano") || l.contains(":1b");
        (!unstable, !lite, model_version(&l))
    };
    for want in families {
        let best = usable
            .iter()
            .filter(|m| m.to_lowercase().contains(want))
            .max_by(|a, b| rank(a).partial_cmp(&rank(b)).unwrap_or(std::cmp::Ordering::Equal));
        if let Some(m) = best {
            return Some(m.clone());
        }
    }
    usable.first().cloned()
}

pub fn preferred_model(models: &[String]) -> Option<String> {
    preferred_model_for(models, false)
}

impl Settings {
    /// Provider (with the route's model applied) for everyday chat or deep thinking.
    /// Deep falls back to the everyday route when it isn't set.
    pub fn route(&self, deep: bool) -> Option<ProviderConfig> {
        let pick = |id: &Option<String>, model: &Option<String>| {
            self.provider(id.as_deref()).cloned().map(|mut p| {
                if let Some(m) = model {
                    p.model = m.clone();
                }
                p
            })
        };
        if deep {
            pick(&self.route_heavy, &self.route_heavy_model).or_else(|| self.route(false))
        } else {
            pick(&self.route_casual, &self.route_casual_model)
        }
    }

    pub fn provider(&self, id: Option<&str>) -> Option<&ProviderConfig> {
        let id = id?;
        self.providers.iter().find(|p| p.id == id)
    }

    /// Apply a JSON patch from the UI. Security fields are ignored.
    pub fn apply_patch(&mut self, patch: serde_json::Value) -> Result<(), String> {
        let mut current = serde_json::to_value(&*self).map_err(|e| e.to_string())?;
        let (Some(obj), Some(p)) = (current.as_object_mut(), patch.as_object()) else {
            return Err("patch must be an object".into());
        };
        for (k, v) in p {
            if matches!(
                k.as_str(),
                "tier" | "workspaceFolders" | "tier3Acknowledged" | "enabledPlugins" | "autoApprovePlugins"
            ) {
                continue;
            }
            obj.insert(k.clone(), v.clone());
        }
        let mut next: Settings = serde_json::from_value(current).map_err(|e| e.to_string())?;
        next.sanitize();
        *self = next;
        Ok(())
    }

    /// Quiet hours window, handling wrap past midnight (e.g. 22 → 7).
    pub fn in_quiet_hours(&self, hour: u32) -> bool {
        if !self.quiet_hours_enabled {
            return false;
        }
        let (s, e) = (self.quiet_start as u32, self.quiet_end as u32);
        if s == e {
            false
        } else if s < e {
            (s..e).contains(&hour)
        } else {
            hour >= s || hour < e
        }
    }
}

pub fn load(path: &Path) -> Settings {
    let mut s = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Settings>(&t).ok())
        .unwrap_or_default();
    s.sanitize();
    s
}

pub fn save(path: &Path, s: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp: PathBuf = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(s)?)?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_cannot_touch_security_fields() {
        let mut s = Settings::default();
        s.apply_patch(serde_json::json!({
            "tier": 3, "tier3Acknowledged": true, "workspaceFolders": ["/"], "size": 5000, "language": "ja",
            "enabledPlugins": ["evil"], "autoApprovePlugins": ["evil"]
        }))
        .unwrap();
        assert_eq!(s.tier, 1);
        assert!(s.workspace_folders.is_empty());
        assert!(s.enabled_plugins.is_empty() && s.auto_approve_plugins.is_empty());
        assert_eq!(s.size, SIZE_MAX);
        assert_eq!(s.language, "ja");
    }

    #[test]
    fn tier3_requires_ack() {
        let mut s = Settings { tier: 3, ..Default::default() };
        s.sanitize();
        assert_eq!(s.tier, 1);
    }

    #[test]
    fn idle_timing_is_repaired() {
        let mut s = Settings::default();
        s.apply_patch(serde_json::json!({
            "idleTiming": { "idle_play": [30, 5], "idle_doze": [1, 99999], "bogus": [1, 2] },
            "waterMinutes": 1
        }))
        .unwrap();
        assert_eq!(s.idle_timing["idle_play"], [30, 30]);
        assert_eq!(s.idle_timing["idle_doze"], [IDLE_SECONDS_MIN, IDLE_SECONDS_MAX]);
        assert_eq!(s.idle_timing["gap"], [60, 180]);
        assert!(!s.idle_timing.contains_key("bogus"));
        assert_eq!(s.water_minutes, REMINDER_MIN_MINUTES);
    }

    #[test]
    fn quiet_hours_wrap() {
        let s = Settings { quiet_hours_enabled: true, quiet_start: 22, quiet_end: 7, ..Default::default() };
        assert!(s.in_quiet_hours(23) && s.in_quiet_hours(3) && !s.in_quiet_hours(12));
    }

    #[test]
    fn preferred_model_skips_embeddings() {
        let m = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(preferred_model(&m(&["text-embedding-004", "gemini-2.5-pro", "gemini-2.5-flash"])).as_deref(), Some("gemini-2.5-flash"));
        assert_eq!(preferred_model(&m(&["nomic-embed-text", "llama3.2:latest"])).as_deref(), Some("llama3.2:latest"));
        assert_eq!(preferred_model(&[]), None);
        let g = m(&["gemini-2.5-flash", "gemini-3-flash", "gemini-3-flash-lite", "gemini-3.1-pro-preview", "gemini-2.5-pro", "gemini-live-2.5"]);
        assert_eq!(preferred_model(&g).as_deref(), Some("gemini-3-flash"));
        assert_eq!(preferred_model_for(&g, true).as_deref(), Some("gemini-2.5-pro"));
    }

    #[test]
    fn unknown_route_cleared() {
        let mut s = Settings { route_casual: Some("nope".into()), ..Default::default() };
        s.sanitize();
        assert_eq!(s.route_casual, None);
    }
}
