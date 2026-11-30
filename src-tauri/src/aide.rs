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
/// How many of the newest Slack messages the page reads at once.
const SLACK_KEEP: usize = 300;
/// Sent when a Slack message was kept, so the page can show it.
const SLACK_EVENT: &str = "aide-slack";

#[derive(Default)]
pub struct Aide {
    file: Mutex<()>,
    /// The Slack messages kept, by channel and time, read from the file
    /// once; whatever finds a message, each is kept once.
    slack_kept: Mutex<Option<std::collections::HashSet<String>>>,
}

/// Aide's data folder, which the Slack source keeps its own files in too.
pub(crate) fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    dir(app)
}

/// Whether the Slack message in `channel` at `ts` is kept already.
pub(crate) fn slack_known(app: &AppHandle, channel: &str, ts: &str) -> bool {
    let Some(dir) = dir(app) else { return false };
    let aide = app.state::<Aide>();
    let mut kept = aide.slack_kept.lock().unwrap();
    kept.get_or_insert_with(|| slack_keys(&dir.join(SLACK_FILE))).contains(&format!("{channel}:{ts}"))
}

/// Keeps a Slack message, unless it is kept already, and tells the page;
/// whether it was new.
pub(crate) fn keep_slack(app: &AppHandle, item: &crate::slack::Item) -> bool {
    let Some(dir) = dir(app) else { return false };
    let aide = app.state::<Aide>();
    {
        let _guard = aide.file.lock().unwrap();
        let mut kept = aide.slack_kept.lock().unwrap();
        let kept = kept.get_or_insert_with(|| slack_keys(&dir.join(SLACK_FILE)));
        if !kept.insert(format!("{}:{}", item.channel, item.ts)) {
            return false;
        }
        append_lines(&dir.join(SLACK_FILE), std::slice::from_ref(item));
    }
    let _ = app.emit(SLACK_EVENT, item);
    true
}

/// The Slack messages in `path`, each by its channel and time.
fn slack_keys(path: &Path) -> std::collections::HashSet<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .map(|item| format!("{}:{}", item["channel"].as_str().unwrap_or_default(), item["ts"].as_str().unwrap_or_default()))
        .collect()
}

/// The newest Slack messages kept, newest last.
#[tauri::command]
pub fn aide_slack(app: AppHandle, aide: State<Aide>) -> Vec<Value> {
    let Some(dir) = dir(&app) else { return Vec::new() };
    let _guard = aide.file.lock().unwrap();
    let mut newest: Vec<Value> = page_of(&dir.join(SLACK_FILE), 0, SLACK_KEEP);
    newest.reverse();
    newest
}

/// Whether Aide once read Slack through Claude, which left its runs here:
/// such a user is told Slack now needs their own app (F50-12).
#[tauri::command]
pub fn aide_polled_before(app: AppHandle) -> bool {
    dir(&app).is_some_and(|dir| dir.join("runs.jsonl").is_file())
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

/// A page of what Aide shows past what the page holds, newest first:
/// `limit` kept notifications after the `notices` newest, and `limit` Slack
/// messages after the `slack` newest.
#[tauri::command]
pub fn history_page(app: AppHandle, aide: State<Aide>, notices: usize, slack: usize, limit: usize) -> (Vec<Value>, Vec<Value>) {
    let Some(dir) = dir(&app) else { return (Vec::new(), Vec::new()) };
    let _guard = aide.file.lock().unwrap();
    (page_of(&dir.join(HISTORY_FILE), notices, limit), page_of(&dir.join(SLACK_FILE), slack, limit))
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
