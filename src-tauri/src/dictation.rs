//! Dictation engine: microphone capture (cpal) -> Gemini Live transcription.
//! - Live mode streams PCM16 to the Gemini Live API over WebSocket and types
//!   only *finalized* transcript segments into the focused app, while the
//!   speculative (interim) text stays in the app UI as a live preview.
//! - The full microphone recording is always kept in memory/on disk. If Live
//!   cannot be reached (or the key/model is not available), the recording is
//!   transcribed with the regular file model when the user stops.

use crate::api;
use crate::paste;
use crate::settings::{live_language_code, Settings};
use crate::state::{item_view, now_ms, HistoryItem, HistoryItemView, SessionHandle, SharedState};
use crate::wav;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc::UnboundedSender;
use tokio_tungstenite::tungstenite::Message;

const TARGET_RATE: u32 = 16000;
/// 100 ms of 16 kHz mono audio — the chunk size recommended by Google.
const AUDIO_CHUNK_FRAMES: usize = 1600;
/// Consecutive automatic Live reconnects allowed mid-session.
const MAX_RECONNECTS: u8 = 3;

// ---------------------------------------------------------------------------
// small helpers
// ---------------------------------------------------------------------------

fn overlay_state(app: &AppHandle, state: &str, label: &str) {
    if let Some(w) = app.get_webview_window("overlay") {
        let _ = w.show();
    }
    let _ = app.emit_to(
        "overlay",
        "overlay://state",
        json!({"state": state, "label": label}),
    );
}

fn overlay_hide_delayed(app: &AppHandle) {
    let app = app.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        // Don't hide the overlay of a session that started in the meantime.
        let active = shared_state(&app)
            .lock()
            .map(|g| g.session.is_some())
            .unwrap_or(false);
        if !active {
            if let Some(w) = app.get_webview_window("overlay") {
                let _ = w.hide();
            }
        }
    });
}

fn emit_error(app: &AppHandle, message: &str) {
    let _ = app.emit("dictation://error", json!({"message": message}));
    overlay_state(app, "error", message);
    overlay_hide_delayed(app);
}

fn auto_title(text: &str) -> String {
    let line = text
        .lines()
        .map(|l| l.trim().trim_start_matches('[').trim())
        .find(|l| !l.is_empty())
        .unwrap_or("Dictation");
    let t: String = line.chars().take(64).collect();
    let t = t.trim().to_string();
    if t.is_empty() {
        "Dictation".to_string()
    } else {
        t
    }
}

fn is_no_space_before(c: char) -> bool {
    c.is_ascii_punctuation()
        || matches!(
            c,
            '،' | '؛' | '؟' | '…' | '»' | '«' | '’' | '”' | ')' | ']' | '}'
        )
}

/// Merge a finalized Live segment into the transcript. Returns the new full
/// text and only the piece that still needs to be typed into the focused app.
fn merge_segment(prev: &str, segment: &str) -> (String, String) {
    let segment = segment.trim();
    if segment.is_empty() {
        return (prev.to_string(), String::new());
    }
    let prev_trimmed = prev.trim_end();
    if prev_trimmed.is_empty() {
        return (segment.to_string(), segment.to_string());
    }
    if segment == prev_trimmed {
        return (prev.to_string(), String::new());
    }
    // Most Gemini responses are deltas, but guard against cumulative text.
    if segment.len() > prev_trimmed.len() && segment.starts_with(prev_trimmed) {
        return (segment.to_string(), segment[prev_trimmed.len()..].to_string());
    }
    if prev_trimmed.ends_with(segment) {
        return (prev.to_string(), String::new());
    }
    let first = segment.chars().next().unwrap_or(' ');
    let needs_space = !prev
        .chars()
        .last()
        .map_or(true, |c| c.is_whitespace())
        && !is_no_space_before(first);
    let mut full = prev.to_string();
    let mut typed = String::new();
    if needs_space {
        full.push(' ');
        typed.push(' ');
    }
    full.push_str(segment);
    typed.push_str(segment);
    (full, typed)
}

fn compose_display(final_text: &str, interim: &str) -> String {
    let final_text = final_text.trim_end();
    let interim = interim.trim();
    if interim.is_empty() {
        return final_text.to_string();
    }
    if final_text.is_empty() {
        return interim.to_string();
    }
    let first = interim.chars().next().unwrap_or(' ');
    if is_no_space_before(first) {
        format!("{}{}", final_text, interim)
    } else {
        format!("{} {}", final_text, interim)
    }
}

fn pcm_payload(samples: &[i16]) -> String {
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    let data = B64.encode(&bytes);
    json!({
        "realtimeInput": {
            "audio": {
                "mimeType": "audio/pcm;rate=16000",
                "data": data
            }
        }
    })
    .to_string()
}

/// Append freshly captured samples and send full ~100 ms chunks while enough
/// audio is buffered.
fn feed_audio(pending: &mut Vec<i16>, samples: &[i16], tx: &UnboundedSender<String>) {
    pending.extend_from_slice(samples);
    flush_frames(pending, tx);
}

fn flush_frames(pending: &mut Vec<i16>, tx: &UnboundedSender<String>) {
    while pending.len() >= AUDIO_CHUNK_FRAMES {
        let chunk: Vec<i16> = pending.drain(..AUDIO_CHUNK_FRAMES).collect();
        let _ = tx.send(pcm_payload(&chunk));
    }
}

fn shared_state(app: &AppHandle) -> SharedState {
    let state = app.state::<SharedState>();
    (*state).clone()
}

fn set_session_mode(app: &AppHandle, mode: &str) {
    let shared = shared_state(app);
    if let Ok(mut g) = shared.lock() {
        if let Some(s) = g.session.as_mut() {
            s.mode = mode.to_string();
        }
    };
}

fn library_dir_of(app: &AppHandle) -> PathBuf {
    shared_state(app)
        .lock()
        .map(|g| g.library_dir.clone())
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn session_samples(app: &AppHandle, fallback: &Arc<Mutex<Vec<i16>>>) -> Vec<i16> {
    let shared = shared_state(app);
    let arc = shared
        .lock()
        .ok()
        .and_then(|g| g.session.as_ref().map(|s| s.wav.clone()))
        .unwrap_or_else(|| fallback.clone());
    arc.lock().map(|v| v.clone()).unwrap_or_default()
}

fn bump_quota(app: &AppHandle, model: &str) {
    let shared = shared_state(app);
    if let Ok(mut g) = shared.lock() {
        g.inc_quota(model);
        crate::settings::save_quota(&g.app_data_dir.clone(), &g.quota.clone());
    };
}

// ---------------------------------------------------------------------------
// microphone capture (owns its own std thread, keeps the cpal stream alive)
// ---------------------------------------------------------------------------

fn handle_chunk(
    raw: &[f32],
    in_rate: u32,
    channels: u16,
    tx: &tokio::sync::mpsc::UnboundedSender<Vec<i16>>,
    wav: &Arc<Mutex<Vec<i16>>>,
    level_tx: &tokio::sync::mpsc::UnboundedSender<f32>,
) {
    if raw.is_empty() {
        return;
    }
    let ch = (channels.max(1)) as usize;
    let frames = raw.len() / ch;
    if frames == 0 {
        return;
    }
    let mut mono: Vec<f32> = Vec::with_capacity(frames);
    for i in 0..frames {
        let mut sum = 0f32;
        for c in 0..ch {
            sum += raw[i * ch + c];
        }
        mono.push(sum / ch as f32);
    }
    let out: Vec<i16> = if in_rate == TARGET_RATE {
        mono.iter()
            .map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect()
    } else {
        let ratio = in_rate as f64 / TARGET_RATE as f64;
        let out_len = (mono.len() as f64 / ratio) as usize;
        let mut v = Vec::with_capacity(out_len);
        for j in 0..out_len {
            let pos = j as f64 * ratio;
            let idx = pos.floor() as usize;
            let frac = (pos - idx as f64) as f32;
            let a = mono[idx.min(mono.len() - 1)];
            let b = mono[(idx + 1).min(mono.len() - 1)];
            let s = a + (b - a) * frac;
            v.push((s.clamp(-1.0, 1.0) * 32767.0) as i16);
        }
        v
    };
    if !out.is_empty() {
        let mut sum = 0f64;
        for s in &out {
            let v = *s as f64 / 32768.0;
            sum += v * v;
        }
        let rms = (sum / out.len() as f64).sqrt();
        let _ = level_tx.send((rms * 3.2).clamp(0.0, 1.0) as f32);
        if let Ok(mut w) = wav.lock() {
            w.extend_from_slice(&out);
        }
        let _ = tx.send(out);
    }
}

fn pick_input_device(host: &cpal::Host, wanted: &str) -> Option<cpal::Device> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let wanted = wanted.trim();
    if !wanted.is_empty() {
        if let Ok(devices) = host.input_devices() {
            for d in devices {
                if let Ok(name) = d.name() {
                    if name.trim() == wanted {
                        return Some(d);
                    }
                }
            }
        }
        // Soft match: some drivers append endpoint ids to the name.
        if let Ok(devices) = host.input_devices() {
            for d in devices {
                if let Ok(name) = d.name() {
                    if wanted.len() > 6 && name.contains(wanted) {
                        return Some(d);
                    }
                }
            }
        }
    }
    host.default_input_device()
}

fn spawn_audio_thread(
    app: AppHandle,
    stop_flag: Arc<AtomicBool>,
    tx: tokio::sync::mpsc::UnboundedSender<Vec<i16>>,
    wav: Arc<Mutex<Vec<i16>>>,
    level_tx: tokio::sync::mpsc::UnboundedSender<f32>,
    mic_device: String,
    ready: tokio::sync::oneshot::Sender<Result<(), String>>,
) {
    std::thread::spawn(move || {
        use cpal::traits::{DeviceTrait, StreamTrait};
        let ready = Arc::new(Mutex::new(Some(ready)));
        let fail = {
            let ready = ready.clone();
            move |msg: String| {
                if let Ok(mut slot) = ready.lock() {
                    if let Some(tx) = slot.take() {
                        let _ = tx.send(Err(msg));
                    }
                }
            }
        };

        let host = cpal::default_host();
        let device = match pick_input_device(&host, &mic_device) {
            Some(d) => d,
            None => {
                fail("لم يتم العثور على ميكروفون. وصّل ميك وجرّب تاني".to_string());
                return;
            }
        };
        let supported = match device.default_input_config() {
            Ok(c) => c,
            Err(e) => {
                fail(format!("مش قادر أفتح الميك: {}", e));
                return;
            }
        };
        let in_rate = supported.sample_rate().0;
        let channels = supported.channels();
        let fmt = supported.sample_format();
        let config = supported.config();
        let app_err = app.clone();

        let on_err = move |e: cpal::StreamError| {
            let _ = app_err.emit(
                "dictation://error",
                json!({"message": format!("خطأ في الصوت: {}", e)}),
            );
        };

        let stream_res = match fmt {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    handle_chunk(data, in_rate, channels, &tx, &wav, &level_tx)
                },
                on_err,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    let v: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                    handle_chunk(&v, in_rate, channels, &tx, &wav, &level_tx)
                },
                on_err,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _: &cpal::InputCallbackInfo| {
                    let v: Vec<f32> = data
                        .iter()
                        .map(|&s| (s as f32 - 32768.0) / 32768.0)
                        .collect();
                    handle_chunk(&v, in_rate, channels, &tx, &wav, &level_tx)
                },
                on_err,
                None,
            ),
            other => {
                fail(format!("صيغة صوت غير مدعومة من الميك: {:?}", other));
                return;
            }
        };
        let stream = match stream_res {
            Ok(s) => s,
            Err(e) => {
                fail(format!("مش قادر أبدأ التسجيل من الميك: {}", e));
                return;
            }
        };
        if let Err(e) = stream.play() {
            fail(format!("مش قادر أشغّل الميك: {}", e));
            return;
        }
        if let Ok(mut slot) = ready.lock() {
            if let Some(tx) = slot.take() {
                let _ = tx.send(Ok(()));
            }
        }
        while !stop_flag.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        // stream is dropped here, releasing the microphone
    });
}

// ---------------------------------------------------------------------------
// persistence helpers
// ---------------------------------------------------------------------------

fn persist_item(app: &AppHandle, item: HistoryItem) -> HistoryItemView {
    let shared = shared_state(app);
    let mut g = shared.lock().unwrap();
    let view = item_view(&item, &g.library_dir.clone());
    g.history.insert(0, item);
    let _ = crate::history::save_history(&g.app_data_dir.clone(), &g.history.clone());
    view
}

async fn write_wav_file(
    library: &PathBuf,
    id: &str,
    samples: &[i16],
) -> Result<String, String> {
    tokio::fs::create_dir_all(library)
        .await
        .map_err(|e| format!("فشل تجهيز فولدر المكتبة: {}", e))?;
    let bytes = wav::encode_wav(samples, TARGET_RATE);
    let name = format!("{}.wav", id);
    tokio::fs::write(library.join(&name), bytes)
        .await
        .map_err(|e| format!("فشل حفظ التسجيل: {}", e))?;
    Ok(name)
}

fn make_item(
    id: String,
    text: String,
    model: String,
    settings: &Settings,
    duration_sec: f64,
    source: &str,
    audio_file: Option<String>,
) -> HistoryItem {
    HistoryItem {
        title: auto_title(&text),
        id,
        text,
        model,
        language: settings.language.clone(),
        duration_sec,
        created_at: crate::state::now_sec(),
        bookmarked: false,
        audio_file,
        source: source.to_string(),
    }
}

fn clear_session(app: &AppHandle) {
    let shared = shared_state(app);
    if let Ok(mut g) = shared.lock() {
        g.session = None;
    };
}

/// Drop the session and tell the UI dictation is no longer active.
fn finish_session(app: &AppHandle) {
    clear_session(app);
    let _ = app.emit("dictation://stopped", json!({}));
}

/// The Live connection could not be (re)established: keep recording and
/// transcribe the WAV at stop instead.
fn fall_back_to_file(app: &AppHandle, message: String, started_at: i64) {
    let _ = app.emit("dictation://ws-failed", json!({"message": message}));
    set_session_mode(app, "file-fallback");
    let _ = app.emit(
        "dictation://started",
        json!({"mode": "file-fallback", "at": started_at}),
    );
    overlay_state(app, "listening", "بسجّل… هيفرّغ عند الإيقاف");
}

async fn paste_final(text: String, restore_clipboard: bool) {
    if text.trim().is_empty() {
        return;
    }
    let _ = tokio::task::spawn_blocking(move || {
        let _ = paste::paste_text_to_focus(&text, restore_clipboard);
    })
    .await;
}

// ---------------------------------------------------------------------------
// Gemini Live websocket
// ---------------------------------------------------------------------------

struct LiveConn {
    tx: tokio::sync::mpsc::UnboundedSender<String>,
    alive: Arc<AtomicBool>,
}

fn google_error_text(v: &Value, model: &str) -> String {
    let err = v.get("error").unwrap_or(v);
    let message = err
        .get("message")
        .and_then(|x| x.as_str())
        .unwrap_or("Unknown Live API error");
    let lower = message.to_lowercase();
    if lower.contains("not found") || lower.contains("not supported") {
        format!(
            "موديل Live «{}» مش متاح لمفتاحك أو مش بيدعم النص. جرّب موديل تاني من الإعدادات.\n{}",
            model, message
        )
    } else if lower.contains("api key") || lower.contains("permission") {
        format!(
            "الاتصال بموديل Live اترفض: {}\nاتأكد من المفتاح في الإعدادات.",
            message
        )
    } else {
        format!("جوجل رفض جلسة Live: {}", message)
    }
}

fn close_text(reason: &str, model: &str) -> String {
    let reason = reason.trim();
    if reason.is_empty() {
        format!(
            "موديل Live «{}» قفل الاتصال قبل ما يبدأ. جرّب موديل تاني أو اتأكد إنه متاح لمفتاحك.",
            model
        )
    } else {
        format!("موديل Live «{}» قفل الاتصال: {}", model, reason)
    }
}

async fn connect_live(
    app: &AppHandle,
    api_key: &str,
    settings: &Settings,
    final_text: Arc<Mutex<String>>,
    interim: Arc<Mutex<String>>,
) -> Result<LiveConn, String> {
    let model = settings.effective_live_model();
    let url = format!(
        "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent?key={}",
        api_key
    );
    let (ws, _) = tokio::time::timeout(
        std::time::Duration::from_secs(12),
        tokio_tungstenite::connect_async(&url),
    )
    .await
    .map_err(|_| format!("انتهت مهلة الاتصال بموديل {} (Live).", model))?
    .map_err(|e| format!("فشل الاتصال بموديل {} (Live): {}", model, e))?;

    let (mut ws_write, mut ws_read) = ws.split();

    let lang = live_language_code(&settings.language);
    let mut transcription = json!({ "mode": "VERBATIM" });
    transcription["languageCodes"] = match lang {
        Some(code) => json!([code]),
        None => json!([]),
    };
    let vocab = settings.vocabulary_terms();
    if !vocab.is_empty() {
        transcription["customVocabulary"] = json!(vocab);
    }

    let setup = json!({
        "setup": {
            "model": format!("models/{}", model),
            "generationConfig": { "responseModalities": ["TEXT"] },
            "inputAudioTranscription": transcription,
            "realtimeInputConfig": {
                "automaticActivityDetection": {
                    "prefixPaddingMs": 120,
                    "silenceDurationMs": 550,
                    "startOfSpeechSensitivity": "START_SENSITIVITY_HIGH",
                    "endOfSpeechSensitivity": "END_SENSITIVITY_LOW"
                }
            }
        }
    });
    ws_write
        .send(Message::Text(setup.to_string().into()))
        .await
        .map_err(|e| format!("فشل إرسال إعدادات Live: {}", e))?;

    // Wait for setupComplete so an unavailable model is reported immediately.
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return Err(format!(
                "موديل {} (Live) مأكدش بدء الجلسة. جرّب مرة تانية أو موديل تاني.",
                model
            ));
        }
        match tokio::time::timeout(remaining, ws_read.next()).await {
            Ok(Some(Ok(Message::Text(txt)))) => {
                if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                    if v.get("setupComplete").is_some() {
                        break;
                    }
                    if v.get("error").is_some() {
                        return Err(google_error_text(&v, &model));
                    }
                }
            }
            Ok(Some(Ok(Message::Close(frame)))) => {
                let reason = frame.map(|f| f.reason.to_string()).unwrap_or_default();
                return Err(close_text(&reason, &model));
            }
            Ok(Some(Ok(_))) => continue,
            Ok(Some(Err(e))) => {
                return Err(format!("فشل تجهيز جلسة Live: {}", e));
            }
            Ok(None) => return Err(close_text("", &model)),
            Err(_) => {
                return Err(format!(
                    "موديل {} (Live) مأكدش بدء الجلسة. جرّب موديل تاني.",
                    model
                ))
            }
        }
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let alive = Arc::new(AtomicBool::new(true));

    // Writer task
    tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            if ws_write.send(Message::Text(m.into())).await.is_err() {
                break;
            }
        }
        let _ = ws_write.send(Message::Close(None)).await;
    });

    // Reader task: final segments are typed, interim stays as a preview.
    let alive_r = alive.clone();
    let app_r = app.clone();
    let type_into = settings.type_into_focused;
    let model_r = model.clone();
    tokio::spawn(async move {
        while let Some(msg) = ws_read.next().await {
            let txt = match msg {
                Ok(Message::Text(t)) => t.to_string(),
                Ok(Message::Binary(b)) => match String::from_utf8(b.to_vec()) {
                    Ok(s) => s,
                    Err(_) => continue,
                },
                Ok(Message::Close(_)) => break,
                Ok(_) => continue,
                Err(_) => break,
            };
            let v: Value = match serde_json::from_str(&txt) {
                Ok(v) => v,
                Err(_) => continue,
            };
            if v.get("error").is_some() {
                let _ = app_r.emit(
                    "dictation://ws-failed",
                    json!({"message": google_error_text(&v, &model_r)}),
                );
                break;
            }
            let sc = match v.get("serverContent") {
                Some(sc) => sc,
                None => continue,
            };

            let interim_text = sc
                .get("interimInputTranscription")
                .or_else(|| sc.get("interim_input_transcription"))
                .and_then(|x| x.get("text"))
                .and_then(|x| x.as_str())
                .unwrap_or("");
            if !interim_text.trim().is_empty() {
                let trimmed = interim_text.trim().to_string();
                if let Ok(mut i) = interim.lock() {
                    *i = trimmed.clone();
                }
                let full = {
                    let f = final_text.lock().map(|g| g.clone()).unwrap_or_default();
                    compose_display(&f, &trimmed)
                };
                let _ = app_r.emit(
                    "dictation://partial",
                    json!({"text": full, "interim": trimmed}),
                );
                let _ = app_r.emit_to(
                    "overlay",
                    "overlay://partial",
                    json!({"text": full}),
                );
            }

            let final_chunk = sc
                .get("inputTranscription")
                .or_else(|| sc.get("input_transcription"))
                .and_then(|x| x.get("text"))
                .and_then(|x| x.as_str())
                .unwrap_or("");
            if !final_chunk.trim().is_empty() {
                let (new_full, typed) = {
                    let mut f = final_text.lock().unwrap();
                    let prev = f.clone();
                    let (new_full, typed) = merge_segment(&prev, final_chunk);
                    *f = new_full.clone();
                    (new_full, typed)
                };
                if let Ok(mut i) = interim.lock() {
                    i.clear();
                }
                if type_into && !typed.is_empty() {
                    paste::type_unicode(&typed);
                }
                let _ = app_r.emit(
                    "dictation://partial",
                    json!({"text": new_full, "interim": ""}),
                );
                let _ = app_r.emit_to(
                    "overlay",
                    "overlay://partial",
                    json!({"text": new_full}),
                );
            }
        }
        alive_r.store(false, Ordering::SeqCst);
    });

    Ok(LiveConn { tx, alive })
}

enum ConnectOutcome {
    Connected(LiveConn),
    Failed(String),
    Stopped,
}

/// Run `connect_live` while draining microphone chunks into `pending`, so no
/// audio is lost during the WebSocket handshake. Aborts cleanly on stop.
async fn connect_while_buffering(
    app: &AppHandle,
    api_key: &str,
    settings: &Settings,
    text: &Arc<Mutex<String>>,
    interim: &Arc<Mutex<String>>,
    audio_rx: &mut tokio::sync::mpsc::UnboundedReceiver<Vec<i16>>,
    pending: &mut Vec<i16>,
    stop_rx: &mut tokio::sync::oneshot::Receiver<()>,
) -> ConnectOutcome {
    let fut = connect_live(app, api_key, settings, text.clone(), interim.clone());
    tokio::pin!(fut);
    let guard = tokio::time::sleep(std::time::Duration::from_secs(15));
    tokio::pin!(guard);
    loop {
        tokio::select! {
            res = &mut fut => {
                return match res {
                    Ok(c) => ConnectOutcome::Connected(c),
                    Err(e) => ConnectOutcome::Failed(e),
                };
            }
            maybe = audio_rx.recv() => {
                match maybe {
                    Some(chunk) => pending.extend_from_slice(&chunk),
                    None => return ConnectOutcome::Failed("الميك وقف قبل ما الجلسة تبدأ".to_string()),
                }
            }
            _ = &mut guard => {
                return ConnectOutcome::Failed("الاتصال المباشر خد وقت أطول من اللازم".to_string());
            }
            _ = &mut *stop_rx => {
                return ConnectOutcome::Stopped;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// session lifecycle
// ---------------------------------------------------------------------------

async fn finish_live(
    app: &AppHandle,
    settings: &Settings,
    final_text: &str,
    samples: &[i16],
    duration: f64,
) {
    let id = uuid::Uuid::new_v4().to_string();
    let library = library_dir_of(app);
    let mut audio_file = None;
    if !samples.is_empty() {
        match write_wav_file(&library, &id, samples).await {
            Ok(name) => audio_file = Some(name),
            Err(e) => {
                emit_error(app, &e);
                finish_session(app);
                return;
            }
        }
    }
    let model = settings.effective_live_model();
    let item = make_item(
        id,
        final_text.to_string(),
        model.clone(),
        settings,
        duration,
        "dictation-live",
        audio_file,
    );
    bump_quota(app, &model);
    let view = persist_item(app, item);
    if settings.paste_on_stop && !settings.type_into_focused {
        paste_final(final_text.to_string(), settings.restore_clipboard).await;
    }
    let _ = app.emit(
        "dictation://finished",
        json!({"item": view, "text": final_text}),
    );
    overlay_state(app, "done", "تم");
    overlay_hide_delayed(app);
    finish_session(app);
}

async fn finish_file(
    app: &AppHandle,
    settings: &Settings,
    api_key: &str,
    samples: &[i16],
    duration: f64,
) {
    if api_key.trim().is_empty() {
        emit_error(
            app,
            "مفيش مفتاح Google AI Studio. ضيفه من الإعدادات الأول عشان أقدر أفرّغ التسجيل.",
        );
        finish_session(app);
        return;
    }
    let id = uuid::Uuid::new_v4().to_string();
    let library = library_dir_of(app);
    let name = match write_wav_file(&library, &id, samples).await {
        Ok(n) => n,
        Err(e) => {
            emit_error(app, &e);
            finish_session(app);
            return;
        }
    };
    let path = library.join(&name);
    let model = settings.effective_file_model();
    let _ = app.emit("dictation://transcribing", json!({}));
    let result =
        api::transcribe_audio_file(&Some(app.clone()), api_key, &model, &path, settings).await;
    match result {
        Ok(raw) => {
            let text = raw.trim().to_string();
            if text.is_empty() {
                let _ = tokio::fs::remove_file(&path).await;
                emit_error(
                    app,
                    "جوجل مرجّعش نص من التسجيل. جرّب تتكلم أوضح أو مدة أطول شوية.",
                );
                finish_session(app);
                return;
            }
            let item = make_item(
                id,
                text.clone(),
                model.clone(),
                settings,
                duration,
                "dictation-file",
                Some(name),
            );
            bump_quota(app, &model);
            let view = persist_item(app, item);
            if settings.paste_on_stop {
                paste_final(text.clone(), settings.restore_clipboard).await;
            }
            let _ = app.emit(
                "dictation://finished",
                json!({"item": view, "text": text}),
            );
            overlay_state(app, "done", "تم");
            overlay_hide_delayed(app);
            finish_session(app);
        }
        Err(e) => {
            let _ = tokio::fs::remove_file(&path).await;
            emit_error(app, &e);
            finish_session(app);
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_session(
    app: AppHandle,
    settings: Settings,
    api_key: String,
    started_at: i64,
    text: Arc<Mutex<String>>,
    interim: Arc<Mutex<String>>,
    wav_buf: Arc<Mutex<Vec<i16>>>,
    live_connected: Arc<AtomicBool>,
    mic_stop: Arc<AtomicBool>,
    mut stop_rx: tokio::sync::oneshot::Receiver<()>,
) {
    let (audio_tx, mut audio_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<i16>>();
    let (level_tx, mut level_rx) = tokio::sync::mpsc::unbounded_channel::<f32>();
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel::<Result<(), String>>();

    // Start capturing immediately; the socket handshake happens in parallel.
    spawn_audio_thread(
        app.clone(),
        mic_stop.clone(),
        audio_tx,
        wav_buf.clone(),
        level_tx,
        settings.mic_device.clone(),
        ready_tx,
    );

    // Microphone level meter for the main window.
    {
        let app_level = app.clone();
        tauri::async_runtime::spawn(async move {
            let mut last = std::time::Instant::now() - std::time::Duration::from_millis(200);
            while let Some(level) = level_rx.recv().await {
                if last.elapsed() >= std::time::Duration::from_millis(90) {
                    let _ = app_level.emit("dictation://level", json!({"level": level}));
                    last = std::time::Instant::now();
                }
            }
        });
    }

    match tokio::time::timeout(std::time::Duration::from_secs(6), ready_rx).await {
        Ok(Ok(Ok(()))) => {}
        Ok(Ok(Err(msg))) => {
            mic_stop.store(true, Ordering::SeqCst);
            emit_error(&app, &msg);
            finish_session(&app);
            return;
        }
        _ => {
            mic_stop.store(true, Ordering::SeqCst);
            emit_error(
                &app,
                "الميك مأكدش إنه بدأ. اقفل أي برنامج تاني بيستخدمه وجرّب تاني.",
            );
            finish_session(&app);
            return;
        }
    }

    let mut conn: Option<LiveConn> = None;
    let mut pending: Vec<i16> = Vec::new();
    let mut stopped = false;
    let mut fail_streak: u8 = 0;

    // Initial Live connection: always try first, fall back to file mode.
    if !api_key.trim().is_empty() {
        match connect_while_buffering(
            &app,
            &api_key,
            &settings,
            &text,
            &interim,
            &mut audio_rx,
            &mut pending,
            &mut stop_rx,
        )
        .await
        {
            ConnectOutcome::Connected(c) => {
                live_connected.store(true, Ordering::SeqCst);
                set_session_mode(&app, "live");
                overlay_state(&app, "listening", "بتكلم…");
                flush_frames(&mut pending, &c.tx);
                conn = Some(c);
            }
            ConnectOutcome::Stopped => stopped = true,
            ConnectOutcome::Failed(e) => {
                fall_back_to_file(
                    &app,
                    format!(
                        "{}\nهنكمّل تسجيل عادي، ولما توقف هفرّغ التسجيل بالكامل.",
                        e
                    ),
                    started_at,
                );
            }
        }
    } else {
        fall_back_to_file(
            &app,
            "مفيش مفتاح Google AI Studio محفوظ. هسجّل، ولما توقف ضيف المفتاح من الإعدادات عشان أفرّغ التسجيل.".to_string(),
            started_at,
        );
    }

    // Recording loop.
    while !stopped {
        let dead = conn
            .as_ref()
            .map(|c| !c.alive.load(Ordering::SeqCst))
            .unwrap_or(false);
        if dead {
            conn = None;
            if let Ok(mut i) = interim.lock() {
                i.clear();
            }
            if live_connected.load(Ordering::SeqCst) && fail_streak < MAX_RECONNECTS {
                overlay_state(&app, "connecting", "بحاول أرجع الاتصال المباشر…");
                let mut reconnected = false;
                while fail_streak < MAX_RECONNECTS && !stopped {
                    fail_streak += 1;
                    match connect_while_buffering(
                        &app,
                        &api_key,
                        &settings,
                        &text,
                        &interim,
                        &mut audio_rx,
                        &mut pending,
                        &mut stop_rx,
                    )
                    .await
                    {
                        ConnectOutcome::Connected(c) => {
                            fail_streak = 0;
                            flush_frames(&mut pending, &c.tx);
                            conn = Some(c);
                            overlay_state(&app, "listening", "بتكلم…");
                            reconnected = true;
                            break;
                        }
                        ConnectOutcome::Stopped => stopped = true,
                        ConnectOutcome::Failed(e) => {
                            let _ = app.emit(
                                "dictation://ws-failed",
                                json!({"message": format!(
                                    "انقطع الاتصال المباشر (محاولة {}/{}): {}",
                                    fail_streak, MAX_RECONNECTS, e
                                )}),
                            );
                            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                        }
                    }
                }
                if !stopped && !reconnected {
                    fall_back_to_file(
                        &app,
                        "تعذّر رجوع الاتصال المباشر. هكمّل تسجيل، والنص اللي اتكتب لحد دلوقتي محفوظ.".to_string(),
                        started_at,
                    );
                }
            }
        }
        if stopped {
            break;
        }

        tokio::select! {
            _ = &mut stop_rx => {
                stopped = true;
            }
            maybe = audio_rx.recv() => {
                match maybe {
                    Some(samples) => {
                        if let Some(c) = &conn {
                            if c.alive.load(Ordering::SeqCst) {
                                feed_audio(&mut pending, &samples, &c.tx);
                            }
                        }
                    }
                    None => {
                        stopped = true;
                    }
                }
            }
            _ = tokio::time::sleep(std::time::Duration::from_millis(120)) => {}
        }
    }

    // Shutdown: flush the tail, ask for the final transcript, then stop mic.
    overlay_state(&app, "processing", "بيفرّغ…");
    if let Some(c) = &conn {
        if !pending.is_empty() {
            let _ = c.tx.send(pcm_payload(&pending));
            pending.clear();
        }
        if c.alive.load(Ordering::SeqCst) {
            let _ = c
                .tx
                .send(json!({"realtimeInput": {"audioStreamEnd": true}}).to_string());
        }
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    }
    mic_stop.store(true, Ordering::SeqCst);
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;

    let samples = session_samples(&app, &wav_buf);
    let duration = samples.len() as f64 / TARGET_RATE as f64;
    let live_ok = live_connected.load(Ordering::SeqCst);
    let mut final_text = text.lock().map(|t| t.trim().to_string()).unwrap_or_default();
    if final_text.is_empty() {
        final_text = interim.lock().map(|t| t.trim().to_string()).unwrap_or_default();
    }

    if live_ok && !final_text.is_empty() {
        finish_live(&app, &settings, &final_text, &samples, duration).await;
    } else if duration >= 0.2 {
        finish_file(&app, &settings, &api_key, &samples, duration).await;
    } else {
        emit_error(
            &app,
            "مسمعتش كلام واضح. اتأكد إن الميك شغال وجرّب تاني.",
        );
        finish_session(&app);
    }
}

pub async fn start_dictation(app: AppHandle) -> Result<(), String> {
    let shared = shared_state(&app);
    let text = Arc::new(Mutex::new(String::new()));
    let interim = Arc::new(Mutex::new(String::new()));
    let wav_buf = Arc::new(Mutex::new(Vec::<i16>::new()));
    let live_connected = Arc::new(AtomicBool::new(false));
    let mic_stop = Arc::new(AtomicBool::new(false));
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let stop_once = Arc::new(Mutex::new(Some(stop_tx)));

    // Register the session BEFORE any network work so double-start is blocked.
    let (settings, api_key, started_at) = {
        let mut g = shared.lock().map_err(|_| "حالة البرنامج مش متاحة".to_string())?;
        if g.session.is_some() {
            return Ok(());
        }
        let started_at = now_ms();
        g.session = Some(SessionHandle {
            mode: "live".to_string(),
            started_at,
            stop_once: stop_once.clone(),
            text: text.clone(),
            interim: interim.clone(),
            wav: wav_buf.clone(),
            live_connected: live_connected.clone(),
        });
        (
            g.settings.clone(),
            g.api_key.clone().unwrap_or_default(),
            started_at,
        )
    };

    let _ = app.emit(
        "dictation://started",
        json!({"mode": "live", "at": started_at}),
    );
    overlay_state(&app, "connecting", "بجهّز الميك…");

    let app_task = app.clone();
    tauri::async_runtime::spawn(async move {
        run_session(
            app_task,
            settings,
            api_key,
            started_at,
            text,
            interim,
            wav_buf,
            live_connected,
            mic_stop,
            stop_rx,
        )
        .await;
    });
    Ok(())
}

pub async fn stop_dictation(app: AppHandle) -> Result<(), String> {
    let shared = shared_state(&app);
    let sender = {
        let g = shared.lock().map_err(|_| "حالة البرنامج مش متاحة".to_string())?;
        match &g.session {
            Some(s) => s.stop_once.lock().ok().and_then(|mut slot| slot.take()),
            None => None,
        }
    };
    if let Some(tx) = sender {
        let _ = tx.send(());
    }
    Ok(())
}

pub async fn toggle_dictation(app: AppHandle) -> Result<(), String> {
    let active = {
        let shared = shared_state(&app);
        let g = shared.lock().map_err(|_| "حالة البرنامج مش متاحة".to_string())?;
        g.session.is_some()
    };
    if active {
        stop_dictation(app).await
    } else {
        start_dictation(app).await
    }
}
