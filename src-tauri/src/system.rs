//! Things Hina sets up in the desktop: starting at login and the global chat shortcut.

use crate::state::state;
use crate::window;
use std::sync::atomic::Ordering;
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::GlobalShortcutExt as _;

/// Turn starting at login on or off (an autostart entry for the current program).
pub fn set_autostart(app: &AppHandle, on: bool) -> Result<(), String> {
    let launcher = app.autolaunch();
    if launcher.is_enabled().unwrap_or(!on) == on {
        return Ok(());
    }
    let r = if on { launcher.enable() } else { launcher.disable() };
    r.map_err(|e| format!("couldn't change starting at login: {e}"))
}

/// At launch, when starting at login is on, write the autostart entry again: this puts it
/// back if it went missing and points it at where Hina is now (an AppImage that moved, a
/// reinstall). Dev builds skip it so the entry never points at a build folder.
pub fn refresh_autostart(app: &AppHandle, on: bool) -> Result<(), String> {
    if !on || cfg!(debug_assertions) {
        return Ok(());
    }
    app.autolaunch().enable().map_err(|e| format!("couldn't update starting at login: {e}"))
}

/// Use `keys` (like "Ctrl+Alt+H") as the chat shortcut; empty turns it off.
pub fn set_hotkey(app: &AppHandle, keys: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let keys = keys.trim();
    if keys.is_empty() {
        return Ok(());
    }
    gs.register(keys).map_err(|e| format!("can't use {keys} as a shortcut: {e}"))
}

/// The chat shortcut: open the chat box (bringing Hina back from hiding), focus it if it's
/// open in the background, close it if it's in front.
pub fn toggle_chat(app: &AppHandle) {
    let open = state(app).chat_open.load(Ordering::SeqCst);
    let focused = window::pet(app).and_then(|w| w.is_focused().ok()).unwrap_or(false);
    if open && focused {
        let _ = window::set_chat_open(app, false);
    } else if open {
        if let Some(w) = window::pet(app) {
            let _ = w.set_focus();
        }
    } else {
        window::show_pet(app);
        let _ = window::set_chat_open(app, true);
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;
    use tauri_plugin_global_shortcut::Shortcut;

    #[test]
    fn shortcuts_from_the_settings_parse() {
        for keys in ["Ctrl+Alt+H", "Super+1", "Ctrl+Shift+Space", "Alt+F5"] {
            assert!(Shortcut::from_str(keys).is_ok(), "{keys}");
        }
        assert!(Shortcut::from_str("Ctrl+Alt+").is_err());
    }
}
