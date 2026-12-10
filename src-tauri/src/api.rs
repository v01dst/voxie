use crate::settings::{language_label, strip_models_prefix, Settings};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use std::path::Path;
use tauri::{AppHandle, Emitter};

const INLINE_LIMIT: usize = 15_000_000;

/// Shared HTTP client: reuses connections (keep-alive/TLS) across requests
/// instead of paying a fresh handshake on every transcription.
fn http_client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

pub fn mime_from_path(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "mp4" => "audio/mp4",
        "ogg" => "audio/ogg",
        "opus" => "audio/opus",
        "webm" => "audio/webm",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "aiff" | "aif" => "audio/aiff",
        _ => "audio/mpeg",
    }
}

pub fn is_audio_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    matches!(
        ext.as_str(),
        "mp3" | "wav" | "m4a" | "mp4" | "ogg" | "opus" | "webm" | "flac" | "aac" | "aiff"
            | "aif"
    )
}

pub fn build_transcribe_prompt(settings: &Settings) -> String {
    let mut p = String::from(
        "You are a professional transcriptionist. Transcribe the audio VERBATIM, completely and accurately, word for word, in the language actually spoken. Output ONLY the transcript text: no introductions, no explanations, no commentary, no markdown, no notes about the audio. Never summarize, shorten, paraphrase, correct grammar, or omit anything - include every word exactly as spoken, including repetitions and meaningful filler words.",
    );
    let lang = language_label(&settings.language);
    if lang.is_empty() {
        p.push_str(" Detect the spoken language automatically and transcribe in that same language using its standard script.");
    } else {
        p.push_str(&format!(
            " The spoken language is {}. Transcribe entirely in {} using its standard script and spelling. Keep dialectal wording exactly as pronounced; never translate into another language and never convert a dialect into a formal standard register.",
            lang, lang
        ));
    }
    if settings.timestamps {
        p.push_str(" Before each new segment or speaker change, write a timestamp in [mm:ss] format at the start of the segment.");
    } else {
        p.push_str(" Do NOT add any timestamps.");
    }
    if settings.diarization {
        p.push_str(" Label speakers as \"Speaker 1:\", \"Speaker 2:\" etc. whenever the speaker changes.");
    } else {
        p.push_str(" Do NOT add speaker labels.");
    }
    p.push_str(" Restore natural punctuation and sentence breaks, and start a new paragraph when the speaker pauses for a meaningful break. Do not invent words that were not spoken.");
    p
}

/// Strip model-added "[00:00]" timestamps / "Speaker 1:" prefixes when the
/// user disabled them, so transcripts stay clean even if the model disobeys.
pub fn clean_transcript(text: &str, settings: &Settings) -> String {
    let strip_ts = !settings.timestamps;
    let strip_spk = !settings.diarization;
    if !strip_ts && !strip_spk {
        return text.trim().to_string();
    }
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let mut s = line.trim_start();
        loop {
            let mut changed = false;
            if strip_ts && s.starts_with('[') {
                if let Some(end) = s.find(']') {
                    s = s[end + 1..].trim_start();
                    changed = true;
                }
            }
            if strip_spk {
                let lower = s.to_lowercase();
                if lower.starts_with("speaker") {
                    let rest = s[7..].trim_start();
                    let mut idx = 0;
                    for ch in rest.chars() {
                        if ch.is_ascii_digit() {
                            idx += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    if let Some(after) = rest[idx..].strip_prefix(':') {
                        s = after.trim_start();
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        out.push(s.trim_end().to_string());
    }
    out.join("\n").trim().to_string()
}

fn err_status(status: reqwest::StatusCode, body: &str, model: &str) -> String {
    let snippet: String = body.chars().take(320).collect();
    match status.as_u16() {
        429 => format!(
            "وصلت لحدّ الاستخدام (Quota exceeded) لموديل {}.\nجرّب موديل تاني من الإعدادات ليه حد RPD/RPM أعلى.\n{}",
            model, snippet
        ),
        400 => {
            if body.contains("API key not valid") || body.contains("API_KEY_INVALID") {
                "مفتاح Google AI Studio غير صالح. اتأكد من المفتاح في الإعدادات وانسخه من aistudio.google.com/apikey".to_string()
            } else {
                format!("طلب مرفوض (400): {}\n{}", snippet, model)
            }
        }
        403 => format!(
            "الوصول مرفوض (403) لهذا الموديل/المفتاح. {}\n{}",
            model, snippet
        ),
        404 => format!(
            "الموديل «{}» مش موجود عند مفتاحك. افتح الإعدادات واضغط «اختبار المفتاح» وشوف الموديلات المتاحة، أو اكتب اسم الموديل يدويًا.",
            model
        ),
        _ => format!("خطأ من جوجل ({}): {}", status.as_u16(), snippet),
    }
}

fn progress(app: &Option<AppHandle>, percent: i32, stage: &str) {
    if let Some(a) = app {
        let _ = a.emit(
            "transcribe://progress",
            json!({"percent": percent, "stage": stage}),
        );
    }
}

fn partial(app: &Option<AppHandle>, text: &str) {
    if let Some(a) = app {
        let _ = a.emit("transcribe://partial", json!({"text": text}));
    }
}

/// Raw (untrimmed) text delta from one streamed chunk.
fn extract_delta_text(v: &Value) -> String {
    let mut out = String::new();
    if let Some(parts) = v
        .get("candidates")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(|p| p.as_array())
    {
        for p in parts {
            if let Some(t) = p.get("text").and_then(|x| x.as_str()) {
                out.push_str(t);
            }
        }
    }
    out
}

async fn post_generate(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    body: Value,
) -> Result<String, String> {
    let model = strip_models_prefix(model);
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        model, api_key
    );
    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("فشل الاتصال بجوجل: {}", e))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(err_status(status, &text, &model));
    }
    let v: Value = serde_json::from_str(&text)
        .map_err(|e| format!("رد غير متوقع من جوجل: {} - {}", e, snippet(&text, 200)))?;
    extract_text(&v).ok_or_else(|| {
        if let Some(feedback) = v.get("promptFeedback") {
            format!("الطلب اترفض من فلاتر السلامة: {}", feedback)
        } else {
            "جوجل مرجّعش نص. جرّب ملف تاني أو موديل تاني.".to_string()
        }
    })
}

fn snippet(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn extract_text(v: &Value) -> Option<String> {
    let parts = v
        .get("candidates")?
        .get(0)?
        .get("content")?
        .get("parts")?
        .as_array()?;
    let mut out = String::new();
    for p in parts {
        if let Some(t) = p.get("text").and_then(|x| x.as_str()) {
            out.push_str(t);
        }
    }
    let out = out.trim().to_string();
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Streaming generation via SSE (streamGenerateContent?alt=sse).
/// Emits `transcribe://partial` with the cleaned accumulated text as
/// chunks arrive, so the UI shows words appearing live.
async fn stream_generate(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    body: Value,
    app: &Option<AppHandle>,
    clean_with: Option<&Settings>,
) -> Result<String, String> {
    use futures_util::StreamExt;
    let model = strip_models_prefix(model);
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:streamGenerateContent?alt=sse&key={}",
        model, api_key
    );
    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("فشل الاتصال بجوجل: {}", e))?;
    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(err_status(status, &text, &model));
    }
    let mut acc = String::new();
    let mut buffer = String::new();
    let mut last_emit =
        std::time::Instant::now() - std::time::Duration::from_millis(300);
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("انقطع الاتصال أثناء البث: {}", e))?;
        buffer.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(pos) = buffer.find('\n') {
            let line = buffer[..pos].to_string();
            buffer.drain(..=pos);
            let line = line.trim();
            if let Some(data) = line.strip_prefix("data:") {
                let data = data.trim();
                if data == "[DONE]" || data.is_empty() {
                    continue;
                }
                if let Ok(v) = serde_json::from_str::<Value>(data) {
                    let delta = extract_delta_text(&v);
                    if !delta.is_empty() {
                        acc.push_str(&delta);
                        if last_emit.elapsed() >= std::time::Duration::from_millis(120) {
                            let emit_text = match clean_with {
                                Some(s) => clean_transcript(&acc, s),
                                None => acc.trim().to_string(),
                            };
                            partial(app, &emit_text);
                            last_emit = std::time::Instant::now();
                        }
                    }
                }
            }
        }
    }
    if acc.trim().is_empty() {
        return Err("جوجل مرجّعش نص. جرّب ملف تاني أو موديل تاني.".to_string());
    }
    let final_text = match clean_with {
        Some(s) => clean_transcript(&acc, s),
        None => acc.trim().to_string(),
    };
    partial(app, &final_text);
    Ok(acc)
}

/// Transcribe an audio file using generateContent (inline or Files API).
pub async fn transcribe_audio_file(
    app: &Option<AppHandle>,
    api_key: &str,
    model: &str,
    path: &Path,
    settings: &Settings,
) -> Result<String, String> {
    let client = http_client().clone();
    let mime = mime_from_path(path);
    let prompt = build_transcribe_prompt(settings);
    progress(app, 8, "قراءة الملف الصوتي…");
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|e| format!("مش قادر أقرأ الملف: {}", e))?;

    let audio_part: Value = if bytes.len() <= INLINE_LIMIT {
        progress(app, 20, "رفع الصوت لجوجل…");
        json!({"inlineData": {"mimeType": mime, "data": B64.encode(&bytes)}})
    } else {
        progress(app, 15, "رفع الملف الثقيل عبر Files API…");
        upload_via_files_api(&client, api_key, path, mime, &bytes, app).await?
    };

    progress(app, 55, "جوجل بيفرّغ الصوت — بث مباشر…");
    let body = json!({
        "contents": [{"parts": [audio_part, {"text": prompt}]}],
        "generationConfig": {"temperature": 0.0, "maxOutputTokens": 32768}
    });
    // Preferred: SSE streaming so partial text appears live in the UI.
    // Fallback: classic one-shot request if streaming fails for any reason.
    let text = match stream_generate(&client, api_key, model, body.clone(), app, Some(settings)).await
    {
        Ok(t) => t,
        Err(stream_err) => match post_generate(&client, api_key, model, body).await {
            Ok(t) => t,
            Err(_) => return Err(stream_err),
        },
    };
    progress(app, 100, "خلص!");
    Ok(clean_transcript(&text, settings))
}

async fn upload_via_files_api(
    client: &reqwest::Client,
    api_key: &str,
    path: &Path,
    mime: &str,
    bytes: &[u8],
    app: &Option<AppHandle>,
) -> Result<Value, String> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("audio")
        .to_string();
    let start_url = format!(
        "https://generativelanguage.googleapis.com/upload/v1beta/files?key={}",
        api_key
    );
    let start_resp = client
        .post(&start_url)
        .header("X-Goog-Upload-Command", "start")
        .header("X-Goog-Upload-Header-Content-Length", bytes.len().to_string())
        .header("X-Goog-Upload-Header-Content-Type", mime)
        .json(&json!({"file": {"displayName": file_name}}))
        .send()
        .await
        .map_err(|e| format!("فشل بدء رفع الملف: {}", e))?;
    let status = start_resp.status();
    if !status.is_success() {
        let body = start_resp.text().await.unwrap_or_default();
        return Err(err_status(status, &body, "files-api"));
    }
    let upload_url = start_resp
        .headers()
        .get("x-goog-upload-url")
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| "جوجل مرجّعش رابط رفع الملف".to_string())?
        .to_string();

    let upload_resp = client
        .post(&upload_url)
        .header("X-Goog-Upload-Command", "upload, finalize")
        .header("X-Goog-Upload-Offset", "0")
        .header("Content-Type", mime)
        .body(bytes.to_vec())
        .send()
        .await
        .map_err(|e| format!("فشل رفع الملف: {}", e))?;
    let ustatus = upload_resp.status();
    let utext = upload_resp.text().await.unwrap_or_default();
    if !ustatus.is_success() {
        return Err(err_status(ustatus, &utext, "files-api"));
    }
    let uv: Value =
        serde_json::from_str(&utext).map_err(|e| format!("رد رفع غير متوقع: {}", e))?;
    let file_obj = uv.get("file").cloned().unwrap_or(uv);
    let file_name_res = file_obj
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let file_uri = file_obj
        .get("uri")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    progress(app, 40, "جوجل بيجهّز الملف…");
    // Poll until ACTIVE
    for _ in 0..90 {
        let state = file_obj
            .get("state")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        if state == "ACTIVE" || !file_uri.is_empty() && state.is_empty() {
            break;
        }
        if state == "FAILED" {
            return Err("جوجل فشل في تجهيز الملف الصوتي".to_string());
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let poll_url = format!(
            "https://generativelanguage.googleapis.com/v1beta/{}?key={}",
            file_name_res, api_key
        );
        if let Ok(r) = client.get(&poll_url).send().await {
            if let Ok(t) = r.text().await {
                if let Ok(pv) = serde_json::from_str::<Value>(&t) {
                    if let Some(f) = pv.get("file") {
                        if let Some(s) = f.get("state").and_then(|x| x.as_str()) {
                            if s == "ACTIVE" {
                                break;
                            }
                            if s == "FAILED" {
                                return Err("جوجل فشل في تجهيز الملف الصوتي".to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    // Best-effort cleanup after transcription is done by caller? We delete
    // right after generateContent in transcribe_audio_file via a follow-up
    // call is complex; instead schedule deletion now with delay is wrong.
    // Simpler: leave file to auto-expire (48h) - Google deletes it anyway.
    let _ = file_name_res;
    Ok(json!({"fileData": {"mimeType": mime, "fileUri": file_uri}}))
}

/// List models available to this API key (used to test the key).
pub async fn list_models(api_key: &str) -> Result<Vec<String>, String> {
    let client = http_client().clone();
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models?key={}&pageSize=1000",
        api_key
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("فشل الاتصال بجوجل: {}", e))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(err_status(status, &text, "models"));
    }
    let v: Value =
        serde_json::from_str(&text).map_err(|e| format!("رد غير متوقع: {}", e))?;
    let mut out = Vec::new();
    if let Some(models) = v.get("models").and_then(|m| m.as_array()) {
        for m in models {
            if let Some(name) = m.get("name").and_then(|n| n.as_str()) {
                out.push(strip_models_prefix(name));
            }
        }
    }
    out.sort();
    Ok(out)
}
