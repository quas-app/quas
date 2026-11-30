//! Aide (experimental): what may need the user. Agents' reports reach the
//! page at once through their hooks; this keeps the notifications that
//! leave the page's own store, so Aide can show all of them, and the Slack
//! messages the Slack source keeps (F50-11).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

/// The Slack messages kept, newest last (F50-11).
const SLACK_FILE: &str = "slack.jsonl";
/// Sent when a Slack message was kept, so the page can show it.
const SLACK_EVENT: &str = "aide-slack";

#[derive(Default)]
pub struct Aide {
    file: Mutex<()>,
}

/// Aide's data folder, which the Slack source keeps its own files in too.
pub(crate) fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    dir(app)
}

/// Keeps a Slack message and tells the page.
pub(crate) fn keep_slack(app: &AppHandle, item: &crate::slack::Item) {
    let Some(dir) = dir(app) else { return };
    let aide = app.state::<Aide>();
    {
        let _guard = aide.file.lock().unwrap();
        append_lines(&dir.join(SLACK_FILE), std::slice::from_ref(item));
    }
    let _ = app.emit(SLACK_EVENT, item);
}

fn dir(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?.join("aide");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn append_lines<T: Serialize>(path: &Path, values: &[T]) {
    let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) else { return };
    for value in values {
        if let Ok(line) = serde_json::to_string(value) {
            let _ = writeln!(file, "{line}");
        }
    }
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

/// A page of what Aide shows past what the page holds, newest first: `limit`
/// kept notifications after the `notices` newest.
#[tauri::command]
pub fn history_page(app: AppHandle, aide: State<Aide>, notices: usize, limit: usize) -> Vec<Value> {
    let Some(dir) = dir(&app) else { return Vec::new() };
    let _guard = aide.file.lock().unwrap();
    page_of(&dir.join(HISTORY_FILE), notices, limit)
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
