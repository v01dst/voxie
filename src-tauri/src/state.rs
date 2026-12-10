use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

pub type SharedState = Arc<Mutex<Inner>>;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HistoryItem {
    pub id: String,
    pub title: String,
    pub text: String,
    pub model: String,
    pub language: String,
    pub duration_sec: f64,
    pub created_at: i64,
    pub bookmarked: bool,
    pub audio_file: Option<String>,
    pub source: String, // "file" | "dictation-live" | "dictation-file"
}

impl HistoryItem {
    pub fn audio_abs_path(&self, library_dir: &PathBuf) -> Option<PathBuf> {
        self.audio_file.as_ref().map(|f| library_dir.join(f))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HistoryItemView {
    #[serde(flatten)]
    pub item: HistoryItem,
    pub audio_path: Option<String>,
}

pub fn item_view(item: &HistoryItem, library_dir: &PathBuf) -> HistoryItemView {
    HistoryItemView {
        audio_path: item
            .audio_abs_path(library_dir)
            .map(|p| p.to_string_lossy().to_string()),
        item: item.clone(),
    }
}

/// Handle to a running dictation session (mic capture + Live transcript).
pub struct SessionHandle {
    pub mode: String,
    pub started_at: i64,
    pub stop_once: Arc<Mutex<Option<tokio::sync::oneshot::Sender<()>>>>,
    /// Finalized transcript text.
    pub text: Arc<Mutex<String>>,
    /// Speculative text currently being spoken (never typed into the target app).
    pub interim: Arc<Mutex<String>>,
    /// Raw 16k mono samples, kept for saving + fallback transcription.
    pub wav: Arc<Mutex<Vec<i16>>>,
    pub live_connected: Arc<AtomicBool>,
}

pub struct Inner {
    pub settings: Settings,
    pub api_key: Option<String>,
    pub history: Vec<HistoryItem>,
    /// key: "YYYY-MM-DD|model" -> count of API calls made today-ish (persisted)
    pub quota: HashMap<String, u64>,
    pub app_data_dir: PathBuf,
    pub library_dir: PathBuf,
    pub session: Option<SessionHandle>,
}

impl Inner {
    pub fn today_key(&self, model: &str) -> String {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        format!("{}|{}", today, model)
    }

    pub fn inc_quota(&mut self, model: &str) {
        let k = self.today_key(model);
        *self.quota.entry(k).or_insert(0) += 1;
    }

    pub fn quota_today_map(&self) -> HashMap<String, u64> {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let prefix = format!("{}|", today);
        let mut out = HashMap::new();
        for (k, v) in &self.quota {
            if let Some(model) = k.strip_prefix(&prefix) {
                out.insert(model.to_string(), *v);
            }
        }
        out
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn now_sec() -> i64 {
    chrono::Utc::now().timestamp()
}
