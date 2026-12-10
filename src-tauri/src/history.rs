use crate::state::HistoryItem;
use std::path::{Path, PathBuf};

pub fn history_path(dir: &Path) -> PathBuf {
    dir.join("history.json")
}

pub fn load_history(dir: &Path) -> Vec<HistoryItem> {
    let path = history_path(dir);
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(v) = serde_json::from_str::<Vec<HistoryItem>>(&raw) {
            return v;
        }
    }
    Vec::new()
}

pub fn save_history(dir: &Path, items: &[HistoryItem]) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    let tmp = dir.join("history.json.tmp");
    std::fs::write(&tmp, &raw).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, history_path(dir)).map_err(|e| e.to_string())
}
