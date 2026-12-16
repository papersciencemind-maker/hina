//! Shared app state managed by Tauri.

use crate::chat::ChatSession;
use crate::files::{OrganizePlan, PendingDelete};
use crate::fs_guard::Guard;
use crate::plugins::PluginHost;
use crate::scheduler::Timer;
use crate::settings::{self, Settings};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use tauri::{AppHandle, Emitter, Manager};

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub settings_dirty: AtomicBool,
    pub data_dir: PathBuf,
    pub home: PathBuf,
    /// Interactive regions of the pet window, logical px `[x, y, w, h]`.
    pub hit_rects: Mutex<Vec<[f64; 4]>>,
    /// Window position before entering peek-a-boo (physical px).
    pub pre_peek: Mutex<Option<(i32, i32)>>,
    /// The chat was opened from the hide icon: closing it goes back to the icon. Holds where
    /// Hina stood before hiding, so she still comes back there.
    pub chat_from_peek: Mutex<Option<Option<(i32, i32)>>>,
    /// Where the hide icon was when the chat was opened from it.
    pub icon_pos: Mutex<Option<(i32, i32)>>,
    pub peeking: AtomicBool,
    /// Files the user dropped on Hina (read-only grant).
    pub dropped: Mutex<HashSet<PathBuf>>,
    pub plans: Mutex<HashMap<String, OrganizePlan>>,
    pub pending_deletes: Mutex<HashMap<String, PendingDelete>>,
    pub timers: Mutex<Vec<Timer>>,
    /// Task calendar (tasks.json).
    pub tasks: Mutex<crate::tasks::TaskBook>,
    pub chat: Mutex<ChatSession>,
    pub http: reqwest::Client,
    pub plugins: tokio::sync::Mutex<PluginHost>,
    /// Pending "may Hina run this plugin tool?" questions.
    pub confirms: Mutex<HashMap<String, tokio::sync::oneshot::Sender<bool>>>,
    pub chat_open: AtomicBool,
    /// Documents Hina wrote this session (the chat box may open these).
    pub outputs: Mutex<HashSet<PathBuf>>,
    /// The user is dragging Hina (see `window::drag_start`).
    pub dragging: AtomicBool,
}

impl AppState {
    pub fn new(settings_path: PathBuf, data_dir: PathBuf, home: PathBuf) -> Self {
        let settings = settings::load(&settings_path);
        let resume_dir = data_dir.clone();
        Self {
            settings: Mutex::new(settings),
            settings_path,
            settings_dirty: AtomicBool::new(false),
            timers: Mutex::new(crate::scheduler::load_timers(&data_dir)),
            tasks: Mutex::new(crate::tasks::load(&data_dir)),
            data_dir,
            home,
            hit_rects: Mutex::new(Vec::new()),
            pre_peek: Mutex::new(None),
            chat_from_peek: Mutex::new(None),
            icon_pos: Mutex::new(None),
            peeking: AtomicBool::new(false),
            dropped: Mutex::new(HashSet::new()),
            plans: Mutex::new(HashMap::new()),
            pending_deletes: Mutex::new(HashMap::new()),
            // Pick the conversation up where it was left.
            chat: Mutex::new(ChatSession {
                history: crate::history::resume(&resume_dir, crate::chat::RESUME_MESSAGES),
                ..Default::default()
            }),
            outputs: Mutex::new(HashSet::new()),
            plugins: tokio::sync::Mutex::new(PluginHost::default()),
            confirms: Mutex::new(HashMap::new()),
            chat_open: AtomicBool::new(false),
            dragging: AtomicBool::new(false),
            http: reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(8))
                .timeout(std::time::Duration::from_secs(180))
                .build()
                .expect("http client"),
        }
    }

    /// Change the task calendar, save it and tell the windows.
    pub fn with_tasks<T>(&self, app: &AppHandle, f: impl FnOnce(&mut crate::tasks::TaskBook) -> T) -> T {
        let mut book = self.tasks.lock().unwrap();
        let out = f(&mut book);
        crate::tasks::save(&self.data_dir, &book);
        let _ = app.emit("tasks://changed", &book.tasks);
        out
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn guard(&self) -> Guard {
        let s = self.settings.lock().unwrap();
        let ws: Vec<PathBuf> = s.workspace_folders.iter().map(PathBuf::from).collect();
        Guard::new(s.tier, &self.data_dir, &self.home, &ws)
    }

    pub fn plugins_dir(&self) -> PathBuf {
        self.data_dir.join("plugins")
    }

    pub fn memory_dir(&self) -> PathBuf {
        self.data_dir.join("memory")
    }

    /// Where Hina saves the documents she writes.
    pub fn documents_dir(&self) -> PathBuf {
        self.data_dir.join("documents")
    }

    /// Bytes used by chat history, memory and backups (what the storage limit counts).
    pub fn storage_used(&self) -> (u64, u64) {
        let chat = crate::history::folder_size(&crate::history::dir(&self.data_dir));
        let memory = crate::history::folder_size(&self.memory_dir()) + crate::history::folder_size(&self.data_dir.join("backups"));
        (chat, memory)
    }

    /// Mutate settings, persist, and broadcast to every window.
    pub fn update_settings<F: FnOnce(&mut Settings) -> Result<(), String>>(
        &self,
        app: &AppHandle,
        f: F,
    ) -> Result<Settings, String> {
        let snapshot = {
            let mut s = self.settings.lock().unwrap();
            f(&mut s)?;
            s.sanitize();
            s.clone()
        };
        settings::save(&self.settings_path, &snapshot).map_err(|e| e.to_string())?;
        let _ = app.emit("settings://changed", &snapshot);
        Ok(snapshot)
    }

    pub fn flush_settings(&self) {
        if self.settings_dirty.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let _ = settings::save(&self.settings_path, &self.settings());
        }
    }
}

pub fn state(app: &AppHandle) -> tauri::State<'_, AppState> {
    app.state::<AppState>()
}
