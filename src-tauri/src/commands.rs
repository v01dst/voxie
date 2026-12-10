use crate::api;
use crate::dictation;
use crate::history;
use crate::settings::{save_quota, Settings, SettingsView};
use crate::state::{item_view, HistoryItem, HistoryItemView, Inner, SharedState};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::{AppHandle, Emitter, State};

fn settings_view(g: &Inner) -> SettingsView {
    SettingsView {
        api_key: g.api_key.clone(),
        has_key: g.api_key.as_ref().map(|k| !k.trim().is_empty()).unwrap_or(false),
        quota_today: g.quota_today_map(),
        today: chrono::Local::now().format("%Y-%m-%d").to_string(),
        library_dir: g.library_dir.to_string_lossy().to_string(),
        settings: g.settings.clone(),
    }
}

fn inc_quota_and_save(g: &mut Inner, model: &str) {
    g.inc_quota(model);
    save_quota(&g.app_data_dir.clone(), &g.quota.clone());
}

fn set_autostart(enabled: bool) -> Result<(), String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run_key, _) = hkcu
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .map_err(|e| format!("مش قادر أوصل لمفتاح التشغيل التلقائي: {}", e))?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        run_key
            .set_value("Voxie", &format!("\"{}\" --hidden", exe.display()))
            .map_err(|e| format!("مش قادر أضيف التشغيل التلقائي: {}", e))?;
        // Drop the legacy value left behind by older builds.
        let _ = run_key.delete_value("OXEvo");
    } else {
        let _ = run_key.delete_value("Voxie");
        let _ = run_key.delete_value("OXEvo");
    }
    Ok(())
}

// ---------------------------------------------------------------- settings

#[derive(Deserialize)]
pub struct SaveSettingsInput {
    pub settings: Settings,
    pub api_key: Option<String>,
    pub clear_api_key: bool,
}

#[tauri::command]
pub fn get_settings(state: State<'_, SharedState>) -> SettingsView {
    let g = state.lock().unwrap();
    settings_view(&g)
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, SharedState>,
    input: SaveSettingsInput,
) -> Result<SettingsView, String> {
    set_autostart(input.settings.autostart)?;
    let mut g = state.lock().unwrap();
    let new_key: Option<String> = if input.clear_api_key {
        None
    } else if let Some(k) = input.api_key.clone() {
        let t = k.trim().to_string();
        if t.is_empty() {
            g.api_key.clone()
        } else {
            Some(t)
        }
    } else {
        g.api_key.clone()
    };
    g.settings = input.settings.clone();
    g.api_key = new_key.clone();
    crate::settings::save_settings_file(&g.app_data_dir.clone(), &g.settings.clone(), new_key.as_deref())?;
    Ok(settings_view(&g))
}

#[tauri::command]
pub async fn test_api_key(
    state: State<'_, SharedState>,
    api_key: Option<String>,
) -> Result<Vec<String>, String> {
    let key = match api_key {
        Some(k) if !k.trim().is_empty() => k.trim().to_string(),
        _ => {
            let g = state.lock().unwrap();
            g.api_key
                .clone()
                .filter(|k| !k.trim().is_empty())
                .ok_or_else(|| "اكتب المفتاح الأول في الخانة".to_string())?
        }
    };
    api::list_models(&key).await
}

// ---------------------------------------------------------------- history

#[tauri::command]
pub fn list_history(state: State<'_, SharedState>) -> Vec<HistoryItemView> {
    let g = state.lock().unwrap();
    g.history
        .iter()
        .map(|i| item_view(i, &g.library_dir))
        .collect()
}

#[tauri::command]
pub fn delete_history(state: State<'_, SharedState>, id: String) -> Result<(), String> {
    let mut g = state.lock().unwrap();
    if let Some(pos) = g.history.iter().position(|i| i.id == id) {
        let item = g.history.remove(pos);
        if let Some(abs) = item.audio_abs_path(&g.library_dir.clone()) {
            let _ = std::fs::remove_file(abs);
        }
        history::save_history(&g.app_data_dir.clone(), &g.history.clone())?;
    }
    Ok(())
}

#[tauri::command]
pub fn clear_history(state: State<'_, SharedState>) -> Result<(), String> {
    let mut g = state.lock().unwrap();
    let library_dir = g.library_dir.clone();
    for item in g.history.drain(..) {
        if let Some(abs) = item.audio_abs_path(&library_dir) {
            let _ = std::fs::remove_file(abs);
        }
    }
    history::save_history(&g.app_data_dir.clone(), &g.history.clone())?;
    Ok(())
}

#[tauri::command]
pub fn update_history(
    state: State<'_, SharedState>,
    id: String,
    title: Option<String>,
    bookmarked: Option<bool>,
    text: Option<String>,
) -> Result<HistoryItemView, String> {
    let mut g = state.lock().unwrap();
    {
        let item = g
            .history
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or_else(|| "العنصر مش موجود".to_string())?;
        if let Some(t) = title {
            item.title = t;
        }
        if let Some(b) = bookmarked {
            item.bookmarked = b;
        }
        if let Some(t) = text {
            item.text = t;
        }
    }
    history::save_history(&g.app_data_dir.clone(), &g.history.clone())?;
    let item = g
        .history
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| "العنصر مش موجود".to_string())?;
    Ok(item_view(item, &g.library_dir.clone()))
}

// ---------------------------------------------------------------- dialogs

#[tauri::command]
pub async fn open_audio_dialog() -> Result<Option<String>, String> {
    let p = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("اختر ملف صوتي للتفريغ")
            .add_filter(
                "Audio",
                &["mp3", "wav", "m4a", "ogg", "opus", "webm", "flac", "aac", "mp4"],
            )
            .pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(p.map(|x| x.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn save_text_dialog(
    default_name: String,
    content: String,
) -> Result<Option<String>, String> {
    let p = tokio::task::spawn_blocking(move || {
        let f = rfd::FileDialog::new()
            .set_title("حفظ الملف")
            .set_file_name(&default_name)
            .save_file();
        match f {
            Some(path) => {
                if std::fs::write(&path, &content).is_ok() {
                    Some(path.to_string_lossy().to_string())
                } else {
                    None
                }
            }
            None => None,
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(p)
}

// ---------------------------------------------------------------- transcribe

#[tauri::command]
pub async fn transcribe_file(
    app: AppHandle,
    state: State<'_, SharedState>,
    path: String,
    title: Option<String>,
    duration_sec: Option<f64>,
) -> Result<HistoryItemView, String> {
    let src = Path::new(&path);
    if !api::is_audio_path(src) {
        return Err("نوع الملف ده مش صوتي مدعوم. اختر mp3/wav/m4a/ogg/webm/flac/aac".to_string());
    }
    let (settings, api_key, library_dir) = {
        let g = state.lock().unwrap();
        (
            g.settings.clone(),
            g.api_key.clone(),
            g.library_dir.clone(),
        )
    };
    let api_key = api_key
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| "أضف مفتاح Google AI Studio الأول من الإعدادات".to_string())?;
    let model = settings.effective_file_model();

    let id = uuid::Uuid::new_v4().to_string();
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp3")
        .to_lowercase();
    let dest_name = format!("{}.{}", id, ext);
    let dest = library_dir.join(&dest_name);
    tokio::fs::create_dir_all(&library_dir)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::copy(src, &dest)
        .await
        .map_err(|e| format!("مش قادر أنسخ الملف للمكتبة: {}", e))?;

    let _ = app.emit(
        "transcribe://progress",
        serde_json::json!({"percent": 5, "stage": "بدء التفريغ…"}),
    );
    {
        let mut g = state.lock().unwrap();
        inc_quota_and_save(&mut g, &model);
    }

    match api::transcribe_audio_file(&Some(app.clone()), &api_key, &model, &dest, &settings).await
    {
        Ok(text) => {
            let duration = duration_sec
                .unwrap_or_else(|| crate::wav::wav_duration(&dest).unwrap_or(0.0));
            let item_title = title
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| {
                    src.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Audio file")
                        .to_string()
                });
            let item = HistoryItem {
                id: id.clone(),
                title: item_title,
                text,
                model,
                language: settings.language.clone(),
                duration_sec: duration,
                created_at: crate::state::now_sec(),
                bookmarked: false,
                audio_file: Some(dest_name),
                source: "file".to_string(),
            };
            let mut g = state.lock().unwrap();
            let view = item_view(&item, &g.library_dir.clone());
            g.history.insert(0, item);
            history::save_history(&g.app_data_dir.clone(), &g.history.clone())?;
            Ok(view)
        }
        Err(e) => {
            let _ = tokio::fs::remove_file(&dest).await;
            Err(e)
        }
    }
}

// ---------------------------------------------------------------- dictation

#[derive(Serialize)]
pub struct DictationState {
    pub active: bool,
    pub mode: Option<String>,
    pub started_at: Option<i64>,
    pub text: String,
    pub interim: String,
    pub live: bool,
}

#[tauri::command]
pub fn get_dictation_state(state: State<'_, SharedState>) -> DictationState {
    let g = state.lock().unwrap();
    match &g.session {
        Some(s) => DictationState {
            active: true,
            mode: Some(s.mode.clone()),
            started_at: Some(s.started_at),
            text: s.text.lock().map(|t| t.clone()).unwrap_or_default(),
            interim: s.interim.lock().map(|t| t.clone()).unwrap_or_default(),
            live: s
                .live_connected
                .load(std::sync::atomic::Ordering::SeqCst),
        },
        None => DictationState {
            active: false,
            mode: None,
            started_at: None,
            text: String::new(),
            interim: String::new(),
            live: false,
        },
    }
}

#[tauri::command]
pub async fn start_dictation(app: AppHandle) -> Result<(), String> {
    dictation::start_dictation(app).await
}

#[tauri::command]
pub async fn stop_dictation(app: AppHandle) -> Result<(), String> {
    dictation::stop_dictation(app).await
}

#[tauri::command]
pub async fn toggle_dictation(app: AppHandle) -> Result<(), String> {
    dictation::toggle_dictation(app).await
}

// ---------------------------------------------------------------- system

#[derive(Serialize)]
pub struct MicrophoneList {
    pub default: Option<String>,
    pub devices: Vec<String>,
}

#[tauri::command]
pub fn list_microphones() -> Result<MicrophoneList, String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    let default = host
        .default_input_device()
        .and_then(|d| d.name().ok())
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());
    let mut devices: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if let Ok(list) = host.input_devices() {
        for device in list {
            if let Ok(name) = device.name() {
                let name = name.trim().to_string();
                if !name.is_empty() && seen.insert(name.clone()) {
                    devices.push(name);
                }
            }
        }
    }
    devices.sort();
    Ok(MicrophoneList { default, devices })
}

#[tauri::command]
pub fn open_library_folder(state: State<'_, SharedState>) -> Result<(), String> {
    let dir = {
        let g = state.lock().unwrap();
        g.library_dir.clone()
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("مش قادر أجهّز فولدر المكتبة: {}", e))?;
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("مش قادر أفتح فولدر المكتبة: {}", e))?;
    Ok(())
}

#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    let url = url.trim().to_string();
    let lower = url.to_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err("اللينك لازم يبدأ بـ http:// أو https://".to_string());
    }
    std::process::Command::new("rundll32.exe")
        .arg("url.dll,FileProtocolHandler")
        .arg(&url)
        .spawn()
        .map_err(|e| format!("مش قادر أفتح اللينك: {}", e))?;
    Ok(())
}

// ---------------------------------------------------------------- updates

#[derive(Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| format!("Updater unavailable: {}", e))?;
    let update = updater.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone(),
        date: None,
    }))
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| format!("Updater unavailable: {}", e))?;
    let update = updater.check().await.map_err(|e| e.to_string())?;
    let Some(update) = update else {
        return Ok(false);
    };
    let app_progress = app.clone();
    update
        .download_and_install(
            move |downloaded, total| {
                let _ = app_progress.emit(
                    "updater://progress",
                    serde_json::json!({"downloaded": downloaded, "total": total}),
                );
            },
            {
                let app_done = app.clone();
                move || {
                    let _ = app_done.emit("updater://finished", serde_json::json!({}));
                }
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    app.restart()
}
