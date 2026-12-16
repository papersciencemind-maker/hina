mod chat;
mod commands;
mod docs;
mod files;
mod fs_guard;
mod history;
mod intent;
mod llm;
mod mcp;
mod office;
mod memory;
mod plugin_store;
mod plugins;
mod scheduler;
mod secrets;
mod settings;
mod skins;
mod state;
mod system;
mod web;
mod tasks;
mod updater;
mod window;
mod writer;

use state::AppState;
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{DragDropEvent, Manager, WindowEvent};

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Hina", true, None::<&str>)?;
    let chat = MenuItem::with_id(app, "chat", "Chat", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "peek", "Hide (peek-a-boo)", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show, &chat, &hide, &settings, &sep, &quit])?;
    let mut tray = TrayIconBuilder::with_id("hina").tooltip("Hina").menu(&menu).on_menu_event(|app, event| {
        match event.id.as_ref() {
            "show" => window::show_pet(app),
            "chat" => {
                window::show_pet(app);
                let _ = window::set_chat_open(app, true);
            }
            "peek" => {
                let _ = window::enter_peek(app);
            }
            "settings" => {
                let _ = window::open_settings(app, None);
            }
            "quit" => {
                let st = app.state::<AppState>();
                st.settings_dirty.store(true, Ordering::SeqCst);
                st.flush_settings();
                app.exit(0);
            }
            _ => {}
        }
    });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            window::show_pet(app);
            // `hina --chat` (e.g. from a keyboard shortcut) opens the chat box.
            if args.iter().any(|a| a == "--chat") {
                let _ = window::set_chat_open(app, true);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        system::toggle_chat(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let paths = app.path();
            let data_dir = paths.app_data_dir()?;
            let config_dir = paths.app_config_dir()?;
            let home = paths.home_dir()?;
            std::fs::create_dir_all(data_dir.join("skins"))?;
            let st = AppState::new(config_dir.join("settings.json"), data_dir, home);
            memory::ensure(&st.memory_dir())?;
            if let Err(e) = memory::import_v1(&st.data_dir, &st.memory_dir()) {
                eprintln!("[memory] V1 import skipped: {e}");
            }
            app.manage(st);
            app.manage(updater::Pending::default());

            if let Some(repo_skins) = commands::dev_skins_dir() {
                let _ = app.asset_protocol_scope().allow_directory(repo_skins, true);
            }

            build_tray(app)?;
            let handle = app.handle().clone();
            if let Some(pet) = window::pet(&handle) {
                window::place_initially(&handle, &pet)?;
                // Stay on top, on every workspace.
                let _ = pet.set_visible_on_all_workspaces(true);
                pet.show()?;
                if app.state::<AppState>().settings().hidden {
                    let _ = window::enter_peek(&handle);
                }
            }
            let hotkey = app.state::<AppState>().settings().chat_hotkey;
            if let Err(e) = system::set_hotkey(&handle, &hotkey) {
                eprintln!("chat shortcut: {e}");
            }
            // Train the built-in task detector now, so the first message doesn't wait for it.
            if app.state::<AppState>().settings().task_detect != "off" {
                std::thread::spawn(|| intent::classify("hello"));
            }
            let at_login = app.state::<AppState>().settings().start_at_login;
            if let Err(e) = system::refresh_autostart(&handle, at_login) {
                eprintln!("start at login: {e}");
            }
            std::fs::create_dir_all(app.state::<AppState>().plugins_dir())?;
            tauri::async_runtime::spawn(plugins::start_enabled(handle.clone()));
            // Local providers: load their model lists in the background.
            let h2 = handle.clone();
            tauri::async_runtime::spawn(async move {
                // Load model lists for local servers and every provider with a saved key.
                let providers = h2.state::<state::AppState>().settings().providers;
                for p in providers {
                    if !p.needs_key || secrets::get(&p.id).is_some() {
                        let _ = commands::refresh_models(h2.clone(), p.id).await;
                    }
                }
            });
            window::spawn_click_through(handle.clone());
            updater::spawn(handle.clone());
            scheduler::spawn(handle);
            Ok(())
        })
        .on_window_event(|win, event| {
            if win.label() != window::PET {
                return;
            }
            let app = win.app_handle();
            match event {
                WindowEvent::Moved(pos) => {
                    let st = app.state::<AppState>();
                    if !st.peeking.load(Ordering::SeqCst) && !st.chat_open.load(Ordering::SeqCst) {
                        st.settings.lock().unwrap().position = Some((pos.x, pos.y));
                        st.settings_dirty.store(true, Ordering::SeqCst);
                    }
                }
                WindowEvent::Resized(size) => {
                    // Remember the chat box size the user dragged to.
                    let st = app.state::<AppState>();
                    if st.chat_open.load(Ordering::SeqCst)
                        && let Ok(scale) = win.scale_factor()
                    {
                        let l = size.to_logical::<f64>(scale);
                        st.settings.lock().unwrap().chat_size = Some((l.width.round(), l.height.round()));
                        st.settings_dirty.store(true, Ordering::SeqCst);
                    }
                }
                WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                    tauri::async_runtime::spawn(chat::handle_drop(app.clone(), paths.clone()));
                }
                WindowEvent::Destroyed => {
                    app.state::<AppState>().flush_settings();
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::frontend_log,
            commands::list_skins,
            commands::load_skin,
            commands::save_hitbox,
            commands::open_skins_folder,
            commands::set_hit_rects,
            commands::set_pet_size,
            commands::preview_pet_size,
            commands::set_peek,
            commands::is_peeking,
            commands::open_settings,
            commands::set_chat_open,
            commands::drag_start,
            commands::drag_end,
            commands::is_chat_open,
            commands::refresh_models,
            commands::list_plugins,
            commands::set_plugin_enabled,
            commands::set_plugin_auto_approve,
            commands::restart_plugin,
            commands::create_mcp_plugin,
            commands::plugin_suggestions,
            commands::plugin_search,
            commands::plugin_runtimes,
            commands::plugin_command,
            commands::pick_folder,
            commands::open_url,
            commands::open_plugins_folder,
            commands::answer_tool_confirm,
            commands::quit_app,
            commands::get_settings,
            commands::update_settings,
            commands::set_tier,
            commands::add_workspace_folder,
            commands::remove_workspace_folder,
            commands::permission_info,
            commands::set_api_key,
            commands::api_key_status,
            commands::web_key_status,
            commands::list_models,
            commands::test_provider,
            commands::chat_send,
            commands::pick_attachments,
            commands::chat_history,
            commands::chat_reset,
            commands::chat_log_said,
            commands::storage_info,
            commands::clear_chat_history,
            commands::open_output,
            commands::open_documents_folder,
            commands::chat_note_exchange,
            commands::get_profile,
            commands::save_profile,
            commands::open_memory_folder,
            commands::quick_note,
            commands::chat_say,
            commands::update_check,
            commands::update_install,
            commands::update_just_updated,
            commands::list_timers,
            commands::cancel_timer,
            commands::start_countdown,
            commands::notify_user,
            commands::tasks_list,
            commands::task_save,
            commands::task_delete,
            commands::task_start,
            commands::task_stop,
            commands::get_rhythm,
            commands::apply_plan,
            commands::discard_plan,
            commands::undo_batch,
            commands::confirm_delete,
            commands::cancel_delete,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hina");
}
