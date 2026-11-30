//! Aide (experimental): what may need the user. Agents' reports reach the
//! page at once through their hooks; Slack messages kept before are still
//! shown, and new ones will come through Socket Mode (ADR 0017).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, State};

/// How many items are read at once.
const KEEP: usize = 300;

#[derive(Default)]
pub struct Aide {
    file: Mutex<()>,
}

/// A Slack message kept for the user.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Item {
    pub at: String,
    pub place: String,
    pub from: String,
    pub summary: String,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub link: String,
}

fn dir(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?.join("aide");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// The last lines of a JSON-lines file, as values of `T`.
fn read_lines<T: for<'de> Deserialize<'de>>(path: &Path) -> Vec<T> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let mut values: Vec<T> = text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
    let skip = values.len().saturating_sub(KEEP);
    values.drain(..skip);
    values
}

fn append_lines<T: Serialize>(path: &Path, values: &[T]) {
    let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) else { return };
    for value in values {
        if let Ok(line) = serde_json::to_string(value) {
            let _ = writeln!(file, "{line}");
        }
    }
}

/// The Slack messages kept, the latest last.
#[tauri::command]
pub fn aide_read(app: AppHandle, aide: State<Aide>) -> Vec<Item> {
    let Some(dir) = dir(&app) else { return Vec::new() };
    let _guard = aide.file.lock().unwrap();
    read_lines(&dir.join("items.jsonl"))
}

/// Notifications that left the app's own store (F47-6), kept here instead
/// of dropped, newest last, so Aide can show all of them (F50-4).
const HISTORY_FILE: &str = "history.jsonl";

/// Keeps `notices`, as the page hands them over, in the history.
#[tauri::command]
pub fn history_keep(app: AppHandle, aide: State<Aide>, notices: Vec<Value>) {
    let Some(dir) = dir(&app) else { return };
    let _guard = aide.file.lock().unwrap();
    append_lines(&dir.join(HISTORY_FILE), &notices);
}

/// Older entries of a JSON-lines file, newest first: `limit` of them after
/// skipping the `offset` newest.
fn page_of<T: for<'de> Deserialize<'de>>(path: &Path, offset: usize, limit: usize) -> Vec<T> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    text.lines().rev().skip(offset).take(limit).filter_map(|line| serde_json::from_str(line).ok()).collect()
}

/// A page of what Aide shows past what the page holds, newest first: kept
/// notifications after the `notices` newest, and Slack finds after the
/// `found` newest, `limit` of each.
#[tauri::command]
pub fn history_page(app: AppHandle, aide: State<Aide>, notices: usize, found: usize, limit: usize) -> (Vec<Value>, Vec<Item>) {
    let Some(dir) = dir(&app) else { return (Vec::new(), Vec::new()) };
    let _guard = aide.file.lock().unwrap();
    (page_of(&dir.join(HISTORY_FILE), notices, limit), page_of(&dir.join("items.jsonl"), found, limit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pages_through_a_file_newest_first() {
        let path = std::env::temp_dir().join(format!("quas-history-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&path);
        append_lines(&path, &(1..=5).map(|n| json!({ "at": n })).collect::<Vec<_>>());
        let ats = |page: Vec<Value>| page.iter().map(|value| value["at"].as_u64().unwrap()).collect::<Vec<_>>();
        assert_eq!(ats(page_of(&path, 0, 2)), [5, 4]);
        assert_eq!(ats(page_of(&path, 2, 2)), [3, 2]);
        assert_eq!(ats(page_of(&path, 4, 2)), [1]);
        assert!(page_of::<Value>(&path, 5, 2).is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
