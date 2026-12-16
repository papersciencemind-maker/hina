//! Things Hina sets up in the desktop: starting at login and the global shortcuts.

use crate::settings::Settings;
use crate::state::state;
use crate::window;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::{GlobalShortcutExt as _, Shortcut};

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

/// The global shortcuts in the settings, each with what it does (empty = off).
fn hotkeys(s: &Settings) -> [(Action, &str); 5] {
    [
        (Action::Chat, s.chat_hotkey.trim()),
        (Action::Hide, s.hide_hotkey.trim()),
        (Action::Note, s.note_hotkey.trim()),
        (Action::Timers, s.timer_hotkey.trim()),
        (Action::Tasks, s.task_hotkey.trim()),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Action {
    Chat,
    Hide,
    Note,
    Timers,
    Tasks,
}

/// Register all shortcuts again. One that can't be used (taken by another program, or twice)
/// doesn't stop the others; those are returned as (keys, error).
pub fn set_hotkeys(app: &AppHandle, s: &Settings) -> Vec<(String, String)> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut failed = Vec::new();
    for (_, keys) in hotkeys(s) {
        if !keys.is_empty()
            && let Err(e) = gs.register(keys)
        {
            failed.push((keys.to_string(), format!("can't use {keys} as a shortcut: {e}")));
        }
    }
    failed
}

/// A registered shortcut was pressed.
pub fn on_shortcut(app: &AppHandle, pressed: &Shortcut) {
    let settings = state(app).settings();
    let action = hotkeys(&settings).into_iter().find(|(_, keys)| keys.parse::<Shortcut>().is_ok_and(|k| k == *pressed));
    match action.map(|(a, _)| a) {
        Some(Action::Chat) => toggle_chat(app),
        Some(Action::Hide) => {
            if state(app).peeking.load(Ordering::SeqCst) {
                window::show_pet(app);
            } else {
                let _ = window::enter_peek(app);
            }
        }
        Some(Action::Note) => {
            let _ = window::set_chat_open(app, false);
            window::show_pet(app);
            focus(app);
            let _ = app.emit("pet://note", ());
        }
        Some(Action::Timers) => open_panel(app, "timers"),
        Some(Action::Tasks) => open_panel(app, "tasks"),
        None => {}
    }
}

fn focus(app: &AppHandle) {
    if let Some(w) = window::pet(app) {
        let _ = w.set_focus();
    }
}

/// Open the chat box on its calendar or countdowns.
fn open_panel(app: &AppHandle, panel: &str) {
    let _ = app.emit("chat://panel", panel);
    window::show_pet(app);
    let _ = window::set_chat_open(app, true);
    focus(app);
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
