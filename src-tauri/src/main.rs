#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod commands;
mod dictation;
mod history;
mod hook;
mod paste;
mod settings;
mod state;
mod wav;

use state::SharedState;
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WindowEvent};

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn toggle_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let visible = w.is_visible().unwrap_or(false);
        if visible {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let dir = handle.path().app_data_dir()?;
            let library_dir = dir.join("library");
            std::fs::create_dir_all(&library_dir)?;

            let (settings, api_key) = settings::load_settings(&dir);
            let history_items = history::load_history(&dir);
            let quota = settings::load_quota(&dir);

            let shared: SharedState = Arc::new(Mutex::new(state::Inner {
                settings,
                api_key,
                history: history_items,
                quota,
                app_data_dir: dir.clone(),
                library_dir,
                session: None,
            }));
            app.manage(shared.clone());

            // Tray icon ---------------------------------------------------
            let menu = MenuBuilder::new(&handle)
                .text("open", "Open Voxie")
                .text("toggle", "Start / stop dictation")
                .text("settings", "Settings")
                .separator()
                .text("quit", "Quit")
                .build()?;
            let icon = Image::from_bytes(include_bytes!("../icons/icon.png"))?;
            TrayIconBuilder::with_id("main-tray")
                .icon(icon)
                .menu(&menu)
                .tooltip("Voxie — Live transcription")
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main(app),
                    "settings" => {
                        show_main(app);
                        let _ = app.emit("ui://open-settings", serde_json::json!({}));
                    }
                    "toggle" => {
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = dictation::toggle_dictation(app).await;
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_main(tray.app_handle());
                    }
                })
                .build(&handle)?;

            // Overlay position: 420×92 at the bottom center -----------------
            if let Some(ov) = handle.get_webview_window("overlay") {
                let _ = ov.set_size(tauri::PhysicalSize::new(420, 92));
                if let Ok(Some(mon)) = handle.primary_monitor() {
                    let s = mon.size();
                    let x = ((s.width as i32) - 420) / 2;
                    let y = (s.height as i32) - 110;
                    let _ = ov.set_position(PhysicalPosition::new(x.max(0), y.max(0)));
                }
            }

            // Start hidden when launched via autostart (`--hidden`).
            let launch_hidden = std::env::args().any(|a| a == "--hidden");
            if let Some(main) = handle.get_webview_window("main") {
                if launch_hidden {
                    let _ = main.hide();
                } else {
                    let _ = main.show();
                    let _ = main.set_focus();
                }
            }

            // Global hotkey / mouse hooks --------------------------------
            hook::install(handle.clone(), shared.clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let shared = window.state::<SharedState>();
                    let close_to_tray = shared
                        .lock()
                        .map(|g| g.settings.close_to_tray)
                        .unwrap_or(true);
                    if close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::test_api_key,
            commands::list_history,
            commands::delete_history,
            commands::clear_history,
            commands::update_history,
            commands::open_audio_dialog,
            commands::save_text_dialog,
            commands::transcribe_file,
            commands::get_dictation_state,
            commands::start_dictation,
            commands::stop_dictation,
            commands::toggle_dictation,
            commands::list_microphones,
            commands::open_library_folder,
            commands::open_url,
            commands::check_for_updates,
            commands::install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running Voxie Transcribe");
}
