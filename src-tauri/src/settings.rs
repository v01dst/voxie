use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    pub file_model: String,
    pub live_model: String,
    pub custom_file_model: String,
    pub custom_live_model: String,
    /// f9_toggle | f9_hold | f8_toggle | f8_hold | ctrl_alt_space_toggle |
    /// right_ctrl_hold | mouse4_hold | mouse5_hold | mouse4_toggle | mouse5_toggle
    pub trigger: String,
    /// auto | <language label, e.g. "Arabic (Egyptian dialect)">
    pub language: String,
    /// accurate | selected
    #[serde(default = "default_quality")]
    pub quality: String,
    pub timestamps: bool,
    pub diarization: bool,
    /// Live mode: type finalized words into the focused app as they are spoken.
    pub type_into_focused: bool,
    /// Paste the final text at the cursor when recording stops (fallback path).
    pub paste_on_stop: bool,
    /// Restore the previous clipboard contents after pasting.
    pub restore_clipboard: bool,
    pub autostart: bool,
    pub close_to_tray: bool,
    /// Preferred microphone name. Empty = system default.
    #[serde(default)]
    pub mic_device: String,
    /// Comma-separated names / terms to bias live transcription.
    #[serde(default)]
    pub custom_vocabulary: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            file_model: "gemini-3.5-flash-lite".to_string(),
            live_model: "gemini-3.5-transcribe-live".to_string(),
            custom_file_model: String::new(),
            custom_live_model: String::new(),
            trigger: "f9_toggle".to_string(),
            language: "auto".to_string(),
            quality: "accurate".to_string(),
            timestamps: false,
            diarization: false,
            type_into_focused: true,
            paste_on_stop: true,
            restore_clipboard: true,
            autostart: false,
            close_to_tray: true,
            mic_device: String::new(),
            custom_vocabulary: String::new(),
        }
    }
}

impl Settings {
    pub fn effective_file_model(&self) -> String {
        let c = self.custom_file_model.trim();
        if !c.is_empty() {
            return strip_models_prefix(c);
        }
        if self.quality == "accurate" {
            return "gemini-3.5-flash".to_string();
        }
        strip_models_prefix(&self.file_model)
    }

    pub fn effective_live_model(&self) -> String {
        let c = self.custom_live_model.trim();
        if !c.is_empty() {
            strip_models_prefix(c)
        } else {
            strip_models_prefix(&self.live_model)
        }
    }

    pub fn vocabulary_terms(&self) -> Vec<String> {
        self.custom_vocabulary
            .split(|c| c == ',' || c == '\n' || c == ';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .take(200)
            .collect()
    }
}

pub fn default_quality() -> String {
    "accurate".to_string()
}

pub fn strip_models_prefix(m: &str) -> String {
    let m = m.trim();
    m.strip_prefix("models/").unwrap_or(m).to_string()
}

/// Map the language picker labels to BCP-47 codes supported by
/// gemini-3.5-transcribe-live. Unknown / unsupported labels fall back to
/// automatic detection by returning `None`.
pub fn live_language_code(label: &str) -> Option<&'static str> {
    let l = label.trim();
    if l.is_empty() || l.eq_ignore_ascii_case("auto") {
        return None;
    }
    let code = match l {
        "Arabic (Egyptian dialect)" => "ar-EG",
        "Arabic (Modern Standard)" => "ar-EG",
        "English" => "en-US",
        "Spanish" => "es-ES",
        "French" => "fr-FR",
        "German" => "de-DE",
        "Italian" => "it-IT",
        "Portuguese" => "pt-PT",
        "Brazilian Portuguese" => "pt-BR",
        "Dutch" => "nl-NL",
        "Russian" => "ru-RU",
        "Ukrainian" => "uk-UA",
        "Polish" => "pl-PL",
        "Turkish" => "tr-TR",
        "Swedish" => "sv-SE",
        "Norwegian (Bokmål)" => "nb-NO",
        "Danish" => "da-DK",
        "Finnish" => "fi-FI",
        "Czech" => "cs-CZ",
        "Slovak" => "sk-SK",
        "Hungarian" => "hu-HU",
        "Romanian" => "ro-RO",
        "Bulgarian" => "bg-BG",
        "Greek" => "el-GR",
        "Serbian" => "sr-RS",
        "Croatian" => "hr-HR",
        "Slovenian" => "sl-SI",
        "Lithuanian" => "lt-LT",
        "Latvian" => "lv-LV",
        "Estonian" => "et-EE",
        "Catalan" => "ca-ES",
        "Hebrew" => "he-IL",
        "Persian (Farsi)" => "fa-IR",
        "Hindi" => "hi-IN",
        "Bengali" => "bn-IN",
        "Tamil" => "ta-IN",
        "Telugu" => "te-IN",
        "Marathi" => "mr-IN",
        "Gujarati" => "gu-IN",
        "Kannada" => "kn-IN",
        "Malayalam" => "ml-IN",
        "Punjabi" => "pa-IN",
        "Nepali" => "ne-NP",
        "Thai" => "th-TH",
        "Vietnamese" => "vi-VN",
        "Indonesian" => "id-ID",
        "Malay" => "ms-MY",
        "Filipino (Tagalog)" => "fil-PH",
        "Chinese (Mandarin)" => "cmn-Hans-CN",
        "Japanese" => "ja-JP",
        "Korean" => "ko-KR",
        "Mongolian" => "mn-MN",
        "Amharic" => "am-ET",
        "Hausa" => "ha-NG",
        "Swahili" => "sw-KE",
        "Afrikaans" => "af-ZA",
        _ => return None,
    };
    Some(code)
}

pub fn language_label(code: &str) -> &str {
    match code {
        "" | "auto" => "",
        // legacy short codes from older settings
        "ar" => "Arabic (Modern Standard)",
        "en" => "English",
        "fr" => "French",
        "de" => "German",
        "es" => "Spanish",
        "tr" => "Turkish",
        "ur" => "Urdu",
        "hi" => "Hindi",
        _ => code,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SettingsFile {
    pub settings: Settings,
    /// DPAPI-encrypted (or fallback-encoded) API key
    pub api_key_enc: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SettingsView {
    #[serde(flatten)]
    pub settings: Settings,
    pub api_key: Option<String>,
    pub has_key: bool,
    pub quota_today: std::collections::HashMap<String, u64>,
    pub today: String,
    pub library_dir: String,
}

pub fn settings_file_path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

pub fn load_settings(dir: &Path) -> (Settings, Option<String>) {
    let path = settings_file_path(dir);
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(f) = serde_json::from_str::<SettingsFile>(&raw) {
            let key = f.api_key_enc.as_deref().and_then(decrypt_key);
            return (f.settings, key);
        }
    }
    (Settings::default(), None)
}

pub fn save_settings_file(
    dir: &Path,
    settings: &Settings,
    plain_key: Option<&str>,
) -> Result<(), String> {
    let enc = plain_key.and_then(encrypt_key);
    let file = SettingsFile {
        settings: settings.clone(),
        api_key_enc: enc,
    };
    let raw = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("settings.json.tmp");
    std::fs::write(&tmp, raw).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, settings_file_path(dir)).map_err(|e| e.to_string())
}

pub fn quota_path(dir: &Path) -> PathBuf {
    dir.join("quota.json")
}

pub fn load_quota(dir: &Path) -> std::collections::HashMap<String, u64> {
    let path = quota_path(dir);
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(m) = serde_json::from_str::<std::collections::HashMap<String, u64>>(&raw) {
            return m;
        }
    }
    std::collections::HashMap::new()
}

pub fn save_quota(dir: &Path, quota: &std::collections::HashMap<String, u64>) {
    if let Ok(raw) = serde_json::to_string(quota) {
        let _ = std::fs::write(quota_path(dir), raw);
    }
}

// ---------------------------------------------------------------------------
// DPAPI key protection (per-user, Windows). Fallback: base64 with prefix.
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn dpapi_encrypt(plain: &[u8]) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: plain.len() as u32,
            pbData: plain.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok = CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        );
        if ok == 0 {
            return None;
        }
        let data = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(output.pbData as *mut std::ffi::c_void);
        Some(data)
    }
}

#[cfg(windows)]
fn dpapi_decrypt(cipher: &[u8]) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: cipher.len() as u32,
            pbData: cipher.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok = CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        );
        if ok == 0 {
            return None;
        }
        let data = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(output.pbData as *mut std::ffi::c_void);
        Some(data)
    }
}

fn encrypt_key(plain: &str) -> Option<String> {
    #[cfg(windows)]
    {
        if let Some(enc) = dpapi_encrypt(plain.as_bytes()) {
            return Some(format!("dpapi:{}", B64.encode(enc)));
        }
    }
    Some(format!("plain:{}", B64.encode(plain.as_bytes())))
}

fn decrypt_key(stored: &str) -> Option<String> {
    if let Some(rest) = stored.strip_prefix("dpapi:") {
        let bytes = B64.decode(rest).ok()?;
        #[cfg(windows)]
        {
            let plain = dpapi_decrypt(&bytes)?;
            return String::from_utf8(plain).ok();
        }
        #[cfg(not(windows))]
        {
            let _ = bytes;
            return None;
        }
    }
    if let Some(rest) = stored.strip_prefix("plain:") {
        let bytes = B64.decode(rest).ok()?;
        return String::from_utf8(bytes).ok();
    }
    None
}
