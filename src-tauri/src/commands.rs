//! Tauri commands exposed to the WebView. All file paths are validated in Rust.

use crate::chat::{self, ChatError};
use crate::files::{self, FileError};
use crate::llm::{self, Msg};
use crate::memory::{self, Profile};
use crate::scheduler::{self, Rhythm, Timer};
use crate::secrets;
use crate::settings::{ProviderConfig, Settings};
use crate::skins;
use crate::state::AppState;
use crate::tasks;
use crate::window;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, String>;

/// Repo `skins/` (dev builds only), canonicalized so asset-protocol scope checks match.
pub fn dev_skins_dir() -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../skins")).canonicalize().ok()
}

fn skin_roots(app: &AppHandle) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(res) = app.path().resource_dir() {
        roots.push(res.join("skins"));
    }
    // Dev: read the repo's skins directly so calibration edits show up live.
    roots.extend(dev_skins_dir());
    if let Ok(data) = app.path().app_data_dir() {
        roots.push(data.join("skins"));
    }
    roots
}

/// Frontend errors end up in the terminal / journal.
#[tauri::command]
pub fn frontend_log(window: tauri::Window, level: String, message: String) {
    eprintln!("[webview:{}] {level}: {}", window.label(), message.chars().take(2000).collect::<String>());
}

// ---------- skins ----------

#[tauri::command]
pub fn list_skins(app: AppHandle) -> Vec<skins::SkinSummary> {
    skins::list(&skin_roots(&app))
}

#[tauri::command]
pub fn load_skin(app: AppHandle, id: String) -> Result<skins::LoadedSkin, skins::SkinError> {
    skins::load(&skin_roots(&app), &id)
}

/// Dev-only: write calibrated hitboxes back into the repo's skin.json.
#[tauri::command]
pub fn save_hitbox(skin_id: String, image: String, head: skins::Rect, body: skins::Rect) -> Res<()> {
    if !cfg!(debug_assertions) {
        return Err("calibration is only available in development builds".into());
    }
    if !skins::is_plain_file_name(&skin_id) {
        return Err("bad skin id".into());
    }
    let dir = dev_skins_dir().ok_or("repo skins folder not found")?.join(&skin_id);
    let mut m = skins::read_skin(&dir).map_err(|e| e.to_string())?;
    m.hitboxes.per_image.insert(image, skins::HitboxSet { head, body });
    skins::validate(&m, &dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(skins::MANIFEST), text + "\n").map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_skins_folder(app: AppHandle) -> Res<()> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("skins");
    let _ = std::fs::create_dir_all(&dir);
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

// ---------- window ----------

#[tauri::command]
pub fn set_hit_rects(state: State<'_, AppState>, rects: Vec<[f64; 4]>) {
    *state.hit_rects.lock().unwrap() = rects;
}

#[tauri::command]
pub fn set_pet_size(app: AppHandle, state: State<'_, AppState>, size: u32) -> Res<Settings> {
    let s = state.update_settings(&app, |s| {
        s.size = size;
        Ok(())
    })?;
    if let Some(w) = window::pet(&app) {
        window::apply_size(&w, s.size, true).map_err(|e| e.to_string())?;
    }
    Ok(s)
}

/// Resize the pet window while the mouse wheel turns, without saving the size.
#[tauri::command]
pub fn preview_pet_size(app: AppHandle, size: u32) -> Res<()> {
    let size = size.clamp(crate::settings::SIZE_MIN, crate::settings::SIZE_MAX);
    if let Some(w) = window::pet(&app) {
        window::apply_size(&w, size, true).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_peek(app: AppHandle, on: bool) -> Res<()> {
    if on { window::enter_peek(&app) } else { window::exit_peek(&app) }.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn is_peeking(state: State<'_, AppState>) -> bool {
    state.peeking.load(std::sync::atomic::Ordering::SeqCst)
}

#[tauri::command]
pub fn open_settings(app: AppHandle, tab: Option<String>) -> Res<()> {
    window::open_settings(&app, tab.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_chat_open(app: AppHandle, open: bool) -> Res<()> {
    window::set_chat_open(&app, open).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn is_chat_open(state: State<'_, AppState>) -> bool {
    state.chat_open.load(std::sync::atomic::Ordering::SeqCst)
}

#[tauri::command]
pub fn quit_app(app: AppHandle, state: State<'_, AppState>) {
    state.settings_dirty.store(true, std::sync::atomic::Ordering::SeqCst);
    state.flush_settings();
    app.exit(0);
}

// ---------- settings ----------

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn update_settings(app: AppHandle, state: State<'_, AppState>, patch: serde_json::Value) -> Res<Settings> {
    let before = state.settings();
    let s = state.update_settings(&app, |s| s.apply_patch(patch))?;
    let keys = |s: &Settings| {
        [&s.chat_hotkey, &s.hide_hotkey, &s.note_hotkey, &s.timer_hotkey, &s.task_hotkey].map(String::clone)
    };
    // Only a shortcut being changed now is refused; one already taken stays as it is.
    let changed: Vec<String> = keys(&s).into_iter().zip(keys(&before)).filter(|(new, old)| new != old).map(|(new, _)| new).collect();
    let failed = if changed.is_empty() { Vec::new() } else { crate::system::set_hotkeys(&app, &s) };
    if let Some((_, e)) = failed.into_iter().find(|(k, _)| changed.contains(k)) {
        // Keep the shortcuts that worked.
        let _ = crate::system::set_hotkeys(&app, &before);
        let [chat, hide, note, timer, task] = keys(&before);
        state.update_settings(&app, |s| {
            (s.chat_hotkey, s.hide_hotkey, s.note_hotkey, s.timer_hotkey, s.task_hotkey) = (chat, hide, note, timer, task);
            Ok(())
        })?;
        return Err(e);
    }
    if s.start_at_login != before.start_at_login
        && let Err(e) = crate::system::set_autostart(&app, s.start_at_login)
    {
        state.update_settings(&app, |s| {
            s.start_at_login = before.start_at_login;
            Ok(())
        })?;
        return Err(e);
    }
    let peeking = state.peeking.load(std::sync::atomic::Ordering::SeqCst);
    if peeking {
        // Hide mode: the icon follows its settings; Hina's size applies when she comes back.
        if (s.hide_icon_size, &s.hide_corner) != (before.hide_icon_size, &before.hide_corner) {
            let _ = window::place_hide_icon(&app);
        }
    } else if s.size != before.size
        && let Some(w) = window::pet(&app)
    {
        let _ = window::apply_size(&w, s.size, true);
    }
    Ok(s)
}

#[tauri::command]
pub fn set_tier(app: AppHandle, state: State<'_, AppState>, tier: u8, acknowledged: bool) -> Res<Settings> {
    if tier == 3 && !acknowledged {
        return Err("Full Access needs explicit confirmation".into());
    }
    state.update_settings(&app, |s| {
        s.tier = tier.clamp(1, 3);
        s.tier3_acknowledged = tier == 3 && acknowledged;
        Ok(())
    })
}

/// Folder picker runs natively in Rust, so the WebView can't inject arbitrary paths.
#[tauri::command]
pub async fn add_workspace_folder(app: AppHandle) -> Res<Settings> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |f| {
        let _ = tx.send(f);
    });
    let picked = rx.await.map_err(|e| e.to_string())?;
    let Some(fp) = picked else {
        return Ok(app.state::<AppState>().settings());
    };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    let st = app.state::<AppState>();
    let blocked = crate::fs_guard::blacklist_for(&st.home).iter().any(|b| path.starts_with(b) || b.starts_with(&path));
    if blocked || path == st.home || path == std::path::Path::new("/") {
        return Err(format!("{} can't be a workspace folder (sensitive or too broad)", path.display()));
    }
    st.update_settings(&app, |s| {
        let p = path.display().to_string();
        if !s.workspace_folders.contains(&p) {
            s.workspace_folders.push(p);
        }
        Ok(())
    })
}

#[tauri::command]
pub fn remove_workspace_folder(app: AppHandle, state: State<'_, AppState>, path: String) -> Res<Settings> {
    state.update_settings(&app, |s| {
        s.workspace_folders.retain(|p| p != &path);
        Ok(())
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionInfo {
    blacklist: Vec<String>,
    app_data: String,
    home: String,
}

#[tauri::command]
pub fn permission_info(state: State<'_, AppState>) -> PermissionInfo {
    PermissionInfo {
        blacklist: crate::fs_guard::blacklist_for(&state.home).iter().map(|p| p.display().to_string()).collect(),
        app_data: state.data_dir.display().to_string(),
        home: state.home.display().to_string(),
    }
}

// ---------- providers ----------

#[tauri::command]
pub async fn set_api_key(provider_id: String, key: String) -> Res<bool> {
    // Keyring calls block on D-Bus: keep them off the UI thread.
    tauri::async_runtime::spawn_blocking(move || {
        secrets::set(&provider_id, &key)?;
        Ok(secrets::has(&provider_id))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Whether a Brave Search API key is saved (the key itself never leaves the keyring).
#[tauri::command]
pub async fn web_key_status() -> Res<bool> {
    tauri::async_runtime::spawn_blocking(|| secrets::has(crate::web::BRAVE_KEY)).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn api_key_status(state: State<'_, AppState>) -> Res<std::collections::HashMap<String, bool>> {
    let ids: Vec<String> = state.settings().providers.iter().map(|p| p.id.clone()).collect();
    tauri::async_runtime::spawn_blocking(move || ids.into_iter().map(|id| (id.clone(), secrets::has(&id))).collect())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_models(state: State<'_, AppState>, provider: ProviderConfig) -> Result<Vec<String>, ChatError> {
    let key = secrets::get(&provider.id);
    Ok(llm::list_models(&state.http, &provider, key.as_deref()).await?)
}

/// Fetch the provider's model list, cache it, and pick a usable model if the
/// current one isn't offered. Called automatically when a key or URL changes.
#[tauri::command]
pub async fn refresh_models(app: AppHandle, provider_id: String) -> Result<Settings, ChatError> {
    let st = app.state::<AppState>();
    let provider = st
        .settings()
        .providers
        .into_iter()
        .find(|p| p.id == provider_id)
        .ok_or(ChatError { kind: "config".into(), message: "unknown provider".into() })?;
    let key = secrets::get(&provider.id);
    let models = llm::list_models(&st.http, &provider, key.as_deref()).await?;
    st.update_settings(&app, |s| {
        if let Some(p) = s.providers.iter_mut().find(|p| p.id == provider_id) {
            if !models.is_empty() && !models.contains(&p.model)
                && let Some(m) = crate::settings::preferred_model(&models)
            {
                p.model = m;
            }
            p.models = models.clone();
        }
        // Route models that vanished (retired) or were never chosen get a sensible pick.
        if !models.is_empty() {
            for (route, model, deep) in [
                (&s.route_casual, &mut s.route_casual_model, false),
                (&s.route_heavy, &mut s.route_heavy_model, true),
            ] {
                if route.as_deref() == Some(provider_id.as_str())
                    && model.as_ref().is_none_or(|m| !models.contains(m))
                {
                    *model = crate::settings::preferred_model_for(&models, deep);
                }
            }
        }
        // First working provider becomes the everyday chat model.
        if s.route_casual.is_none() {
            s.route_casual = Some(provider_id.clone());
        }
        Ok(())
    })
    .map_err(|message| ChatError { kind: "other".into(), message })
}

#[tauri::command]
pub async fn test_provider(state: State<'_, AppState>, provider: ProviderConfig) -> Result<String, ChatError> {
    let key = secrets::get(&provider.id);
    let r = llm::complete(&state.http, &provider, key.as_deref(), &llm::Prompt::plain("Reply with one short friendly word."), &[Msg::user("ping")], &[])
        .await?;
    Ok(r.text)
}

// ---------- chat ----------

#[tauri::command]
pub fn chat_send(app: AppHandle, text: String, files: Option<Vec<String>>) {
    let text = text.trim().to_string();
    let files: Vec<PathBuf> = files.unwrap_or_default().into_iter().map(PathBuf::from).collect();
    if files.is_empty() {
        if !text.is_empty() {
            tauri::async_runtime::spawn(chat::send(app, text));
        }
        return;
    }
    tauri::async_runtime::spawn(chat::send_with_files(app, text, files));
}

/// File picker for attachments. Runs natively in Rust, so the WebView can't
/// grant itself access to arbitrary paths.
#[tauri::command]
pub async fn pick_attachments(app: AppHandle) -> Res<Vec<chat::Attachment>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Documents", crate::docs::DOC_EXTENSIONS)
        .add_filter("All files", &["*"])
        .pick_files(move |f| {
            let _ = tx.send(f);
        });
    let picked = rx.await.map_err(|e| e.to_string())?.unwrap_or_default();
    let paths: Vec<PathBuf> = picked.into_iter().filter_map(|f| f.into_path().ok()).take(chat::MAX_ATTACHMENTS).collect();
    let (ok, errors) = chat::grant_attachments(&app, &paths);
    if ok.is_empty() && !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(ok)
}

#[derive(Serialize)]
pub struct HistoryPage {
    entries: Vec<crate::history::Entry>,
    /// Older messages exist (scroll up for more).
    more: bool,
}

/// The newest `limit` messages of the chat log.
#[tauri::command]
pub fn chat_history(state: State<'_, AppState>, limit: Option<usize>) -> HistoryPage {
    let (entries, more) = crate::history::latest(&state.data_dir, limit.unwrap_or(60).clamp(1, 5000));
    HistoryPage { entries, more }
}

/// Something Hina said without the AI (the day's plan): keep it in the chat, optionally notify.
#[tauri::command]
pub fn chat_log_said(app: AppHandle, text: String, notify: bool) {
    chat::log_said(&app, &text);
    if notify {
        scheduler::notify(&app, "📅 Hina", &text);
    }
}

/// A system notification with words from the pet window (reminders while she hides).
#[tauri::command]
pub fn notify_user(app: AppHandle, text: String) {
    scheduler::notify(&app, "Hina", &text);
}

/// 🧹 New conversation: the log keeps the old one.
#[tauri::command]
pub fn chat_reset(app: AppHandle) {
    chat::new_conversation(&app);
    let _ = app.emit("chat://reset", ());
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    chat_bytes: u64,
    memory_bytes: u64,
    limit_bytes: u64,
    chat_days: usize,
}

#[tauri::command]
pub fn storage_info(state: State<'_, AppState>) -> StorageInfo {
    let (chat_bytes, memory_bytes) = state.storage_used();
    StorageInfo {
        chat_bytes,
        memory_bytes,
        limit_bytes: state.settings().storage_limit_mb as u64 * 1024 * 1024,
        chat_days: crate::history::files(&state.data_dir).len(),
    }
}

/// Move the whole chat log to the Trash (the memory files stay).
#[tauri::command]
pub fn clear_chat_history(app: AppHandle, state: State<'_, AppState>) -> Res<usize> {
    let files = crate::history::files(&state.data_dir);
    let n = files.len();
    if n > 0 {
        trash::delete_all(&files).map_err(|e| e.to_string())?;
    }
    {
        let mut c = state.chat.lock().unwrap();
        c.history.clear();
        c.generation += 1;
    }
    let _ = app.emit("chat://reset", ());
    Ok(n)
}

/// Open a document Hina wrote, or show it in its folder.
#[tauri::command]
pub fn open_output(app: AppHandle, state: State<'_, AppState>, path: String, reveal: bool) -> Res<()> {
    let p = PathBuf::from(&path);
    if !state.outputs.lock().unwrap().contains(&p) {
        return Err("Hina did not write that file in this session".into());
    }
    if reveal {
        app.opener().reveal_item_in_dir(&p).map_err(|e| e.to_string())
    } else {
        app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub fn open_documents_folder(app: AppHandle, state: State<'_, AppState>) -> Res<()> {
    let dir = state.documents_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// Echo a line Hina "said" (reactions, onboarding) into the shared transcript display.
#[tauri::command]
pub fn chat_note_exchange(app: AppHandle, user: String, assistant: String) {
    chat::push_exchange(&app, &user, &assistant);
}

// ---------- plugins ----------

#[tauri::command]
pub async fn list_plugins(app: AppHandle) -> Vec<crate::plugins::PluginInfo> {
    crate::plugins::list(&app).await
}

#[tauri::command]
pub async fn set_plugin_enabled(app: AppHandle, id: String, enabled: bool) -> Res<()> {
    let st = app.state::<AppState>();
    st.update_settings(&app, |s| {
        s.enabled_plugins.retain(|p| p != &id);
        if enabled {
            s.enabled_plugins.push(id.clone());
        }
        Ok(())
    })?;
    if enabled {
        crate::plugins::start(&app, &id).await;
    } else {
        crate::plugins::stop(&app, &id).await;
    }
    let _ = app.emit("plugins://changed", ());
    Ok(())
}

#[tauri::command]
pub fn set_plugin_auto_approve(app: AppHandle, state: State<'_, AppState>, id: String, on: bool) -> Res<Settings> {
    state.update_settings(&app, |s| {
        s.auto_approve_plugins.retain(|p| p != &id);
        if on {
            s.auto_approve_plugins.push(id.clone());
        }
        Ok(())
    })
}

#[tauri::command]
pub async fn restart_plugin(app: AppHandle, id: String) {
    crate::plugins::start(&app, &id).await;
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn create_mcp_plugin(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    command: String,
    args: Vec<String>,
    env: Option<std::collections::BTreeMap<String, String>>,
    secrets: Option<std::collections::BTreeMap<String, String>>,
    description: Option<String>,
) -> Res<String> {
    let root = state.plugins_dir();
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let secrets = secrets.unwrap_or_default();
    let names: Vec<String> = secrets.keys().cloned().collect();
    if names.iter().chain(env.iter().flat_map(|e| e.keys())).any(|n| n.is_empty() || !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
        return Err("variable names may only use letters, digits and _".into());
    }
    let m = crate::plugins::create_mcp_plugin(&root, &name, &command, args, env.unwrap_or_default(), names, description)?;
    // Secret values go to the keyring; plugin.json only names them.
    for (var, value) in secrets {
        if !value.trim().is_empty() {
            secrets::set(&crate::plugin_store::secret_key(&m.id, &var), &value)?;
        }
    }
    let _ = app.emit("plugins://changed", ());
    Ok(m.id)
}

/// Hina's short list of well-known MCP servers.
#[tauri::command]
pub fn plugin_suggestions() -> Vec<crate::plugin_store::Candidate> {
    crate::plugin_store::suggestions()
}

/// Search the public MCP Registry (only the words typed are sent).
#[tauri::command]
pub async fn plugin_search(state: State<'_, AppState>, query: String) -> Res<Vec<crate::plugin_store::Candidate>> {
    crate::plugin_store::search(&state.http, &query).await
}

/// Where npx / uvx are, if installed.
#[tauri::command]
pub fn plugin_runtimes(state: State<'_, AppState>) -> crate::plugin_store::Runtimes {
    crate::plugin_store::runtimes(&state.home)
}

/// Full command line for a candidate (npx/uvx resolved to a full path).
#[tauri::command]
pub fn plugin_command(state: State<'_, AppState>, runtime: String, package: String, args: Vec<String>) -> (String, Vec<String>) {
    crate::plugin_store::command_for(&runtime, &package, &args, &state.home)
}

/// Open a web link (a plugin's source code page) in the browser. https only.
#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Res<()> {
    if !url.starts_with("https://") {
        return Err("only https links can be opened".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Pick a folder for a plugin argument (e.g. the Git repository).
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Res<Option<String>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |f| {
        let _ = tx.send(f);
    });
    let picked = rx.await.map_err(|e| e.to_string())?;
    Ok(picked.and_then(|f| f.into_path().ok()).map(|p| p.display().to_string()))
}

#[tauri::command]
pub fn open_plugins_folder(app: AppHandle, state: State<'_, AppState>) -> Res<()> {
    let dir = state.plugins_dir();
    let _ = std::fs::create_dir_all(&dir);
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// The user's answer to a "run this plugin tool?" card.
#[tauri::command]
pub fn answer_tool_confirm(state: State<'_, AppState>, token: String, allow: bool) {
    if let Some(tx) = state.confirms.lock().unwrap().remove(&token) {
        let _ = tx.send(allow);
    }
}

// ---------- memory & notes ----------

#[tauri::command]
pub fn get_profile(state: State<'_, AppState>) -> Profile {
    memory::read_profile(&state.memory_dir())
}

#[tauri::command]
pub fn save_profile(app: AppHandle, state: State<'_, AppState>, profile: Profile) -> Res<Profile> {
    memory::write_profile(&state.memory_dir(), &profile).map_err(|e| e.to_string())?;
    let _ = app.emit("profile://changed", &profile);
    let _ = app.emit("pet://rhythm", scheduler::rhythm_now(&state));
    Ok(profile)
}

#[tauri::command]
pub fn open_memory_folder(app: AppHandle, state: State<'_, AppState>) -> Res<()> {
    app.opener().open_path(state.memory_dir().to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn quick_note(app: AppHandle, text: String) -> Res<serde_json::Value> {
    let r = chat::quick_note(&app, &text)?;
    // A note the user typed stays in the chat log, like any message (not the AI's notes).
    chat::log_user(&app, &format!("📝 {text}"));
    Ok(r)
}

/// Look for a newer version now (Settings → General → Check now).
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Res<Option<crate::updater::UpdateInfo>> {
    crate::updater::check(&app).await
}

/// Download and install the update, then restart Hina.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Res<()> {
    crate::updater::install(app).await
}

/// The version Hina was just updated from (once, on the first run after an update).
#[tauri::command]
pub fn update_just_updated(app: AppHandle) -> Option<String> {
    crate::updater::just_updated(&app)
}

/// Something Hina says without the AI (e.g. "Noted!" after a quick note), kept in the chat log.
#[tauri::command]
pub fn chat_say(app: AppHandle, text: String) {
    let text: String = text.chars().take(2000).collect();
    if !text.trim().is_empty() {
        chat::log_said(&app, &text);
    }
}

#[tauri::command]
pub fn list_timers(state: State<'_, AppState>) -> Vec<Timer> {
    state.timers.lock().unwrap().clone()
}

/// Start a countdown (⏱️ panel): 1 second to 24 hours.
#[tauri::command]
pub fn start_countdown(app: AppHandle, seconds: i64, label: String) -> Result<Timer, String> {
    if !(1..=24 * 3600).contains(&seconds) {
        return Err("a countdown is 1 second to 24 hours".into());
    }
    Ok(scheduler::start_countdown(&app, seconds, &label))
}

#[tauri::command]
pub fn cancel_timer(app: AppHandle, state: State<'_, AppState>, id: String) {
    let mut t = state.timers.lock().unwrap();
    t.retain(|t| t.id != id);
    scheduler::save_timers(&state.data_dir, &t);
    let _ = app.emit("timers://changed", &*t);
}

// ---------- task calendar ----------

#[tauri::command]
pub fn tasks_list(state: State<'_, AppState>) -> Vec<tasks::Task> {
    state.tasks.lock().unwrap().tasks.clone()
}

#[tauri::command]
pub fn task_save(app: AppHandle, state: State<'_, AppState>, task: tasks::Task) -> Result<tasks::Task, String> {
    state.with_tasks(&app, |b| b.upsert(task))
}

#[tauri::command]
pub fn task_delete(app: AppHandle, state: State<'_, AppState>, id: String) {
    state.with_tasks(&app, |b| b.remove(&id));
}

#[tauri::command]
pub fn task_start(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<tasks::Task, String> {
    state.with_tasks(&app, |b| b.start(&id, chrono::Local::now()))
}

#[tauri::command]
pub fn task_stop(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<tasks::Task, String> {
    state.with_tasks(&app, |b| b.stop(&id))
}

#[tauri::command]
pub fn get_rhythm(state: State<'_, AppState>) -> Rhythm {
    scheduler::rhythm_now(&state)
}

// ---------- files ----------

#[tauri::command]
pub fn apply_plan(app: AppHandle, state: State<'_, AppState>, plan_id: String) -> Result<serde_json::Value, FileError> {
    let plan = state.plans.lock().unwrap().remove(&plan_id).ok_or(FileError::Other("plan expired".into()))?;
    let (batch, moved) = files::apply_plan(&state.guard(), &state.data_dir, &plan)?;
    let _ = app.emit("files://applied", serde_json::json!({"batch": batch, "moved": moved}));
    Ok(serde_json::json!({"batch": batch, "moved": moved}))
}

#[tauri::command]
pub fn discard_plan(state: State<'_, AppState>, plan_id: String) {
    state.plans.lock().unwrap().remove(&plan_id);
}

#[tauri::command]
pub fn undo_batch(state: State<'_, AppState>, batch: Option<String>) -> Result<usize, FileError> {
    let batch = batch.or_else(|| files::last_batch(&state.data_dir)).ok_or(FileError::Other("nothing to undo".into()))?;
    files::undo_batch(&state.guard(), &state.data_dir, &batch)
}

#[tauri::command]
pub fn confirm_delete(state: State<'_, AppState>, token: String) -> Result<usize, FileError> {
    let pending =
        state.pending_deletes.lock().unwrap().remove(&token).ok_or(FileError::Other("request expired".into()))?;
    files::confirm_delete(&state.guard(), &pending)
}

#[tauri::command]
pub fn cancel_delete(state: State<'_, AppState>, token: String) {
    state.pending_deletes.lock().unwrap().remove(&token);
}

#[tauri::command]
pub fn drag_start(app: AppHandle) {
    window::drag_start(&app);
}

#[tauri::command]
pub fn drag_end(app: AppHandle) {
    window::drag_end(&app);
}
