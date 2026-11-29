//! Aide (experimental): gathers what may need the user. Agents' reports
//! reach the page at once through their hooks; Slack is read by Claude Code
//! without a terminal, every ten minutes, backing off to thirty while runs
//! find nothing, and each run's cost is kept, for weighing the feature.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

/// How often the sources are gathered after a run that found something.
const GATHER_EVERY: Duration = Duration::from_secs(10 * 60);
/// The longest wait, after runs that found nothing or failed.
const GATHER_MOST: Duration = Duration::from_secs(30 * 60);
/// How far back the first run reads.
const FIRST_LOOKBACK: Duration = Duration::from_secs(2 * 60 * 60);
/// How long a run may take before it is stopped.
const RUN_LIMIT: Duration = Duration::from_secs(5 * 60);
/// How many items and runs are kept.
const KEEP: usize = 300;
/// Event sent when a run ends, with what it found or why it failed.
const COLLECTED_EVENT: &str = "aide-collected";
/// Event sent when a run starts.
const COLLECTING_EVENT: &str = "aide-collecting";

/// The Slack tools a run may use without asking, which it cannot in `-p`:
/// reading only, through the user's claude.ai connector.
const SLACK_TOOLS: &[&str] = &[
    "mcp__claude_ai_Slack__slack_search_public",
    "mcp__claude_ai_Slack__slack_search_public_and_private",
    "mcp__claude_ai_Slack__slack_search_channels",
    "mcp__claude_ai_Slack__slack_search_users",
    "mcp__claude_ai_Slack__slack_read_channel",
    "mcp__claude_ai_Slack__slack_read_thread",
    "mcp__claude_ai_Slack__slack_read_user_profile",
    "mcp__claude_ai_Slack__slack_list_user_channels",
];

/// What a run is told; `{since}` and `{since_unix}` are filled in.
const SLACK_PROMPT: &str = "You collect, for the user of Quas, Slack messages they may need to act on or know about, posted since {since} (Unix {since_unix}). Look at messages mentioning them, their direct messages, replies in threads they are in, requests made to them, commitments with a date or time, and decisions that change their work. Use the search tools with the after timestamp, and read a thread when a message alone does not tell what it is about. Skip chatter, greetings, and bot messages unless they report something that needs the user. Change nothing and send nothing.

Answer with only a JSON array, no other text, newest first, at most 15 items, [] when there is nothing. Each item: {\"at\": ISO 8601 time of the message, \"place\": channel name or \"DM with <person>\", \"from\": who wrote it, \"summary\": one sentence of what it says, in the message's language, \"why\": a few words on why it may need the user, \"link\": the message's permalink if known}.";

#[derive(Default)]
pub struct Aide {
    running: AtomicBool,
    file: Mutex<()>,
}

/// Something Aide found in Slack.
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

/// One run: when, how it went, and what it cost.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Run {
    /// When it started, in Unix seconds.
    pub at: u64,
    pub source: String,
    pub found: usize,
    pub error: Option<String>,
    pub duration_ms: u64,
    pub turns: u64,
    pub cost_usd: f64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
}

#[derive(Clone, Serialize)]
struct Collected {
    items: Vec<Item>,
    run: Run,
}

fn dir(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?.join("aide");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_secs()).unwrap_or(0)
}

/// `unix` seconds as an ISO 8601 UTC time.
fn iso(unix: u64) -> String {
    let (days, rest) = (unix / 86_400, unix % 86_400);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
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

/// The items in a run's answer: the JSON array in it, wherever it starts.
fn items_in(answer: &str) -> Result<Vec<Item>, String> {
    let (Some(start), Some(end)) = (answer.find('['), answer.rfind(']')) else {
        return Err(format!("no list in the answer: {}", answer.chars().take(200).collect::<String>()));
    };
    serde_json::from_str(&answer[start..=end]).map_err(|error| format!("unreadable list: {error}"))
}

/// A run's record from Claude Code's `--output-format json` result.
fn run_from(at: u64, result: &Value) -> Run {
    let usage = &result["usage"];
    let count = |value: &Value| value.as_u64().unwrap_or(0);
    Run {
        at,
        source: "slack".to_owned(),
        found: 0,
        error: result["is_error"].as_bool().unwrap_or(false).then(|| result["result"].as_str().unwrap_or("failed").to_owned()),
        duration_ms: count(&result["duration_ms"]),
        turns: count(&result["num_turns"]),
        cost_usd: result["total_cost_usd"].as_f64().unwrap_or(0.0),
        input_tokens: count(&usage["input_tokens"]),
        output_tokens: count(&usage["output_tokens"]),
        cache_read_tokens: count(&usage["cache_read_input_tokens"]),
        cache_write_tokens: count(&usage["cache_creation_input_tokens"]),
    }
}

fn failed_run(at: u64, error: String) -> Run {
    Run { at, source: "slack".to_owned(), found: 0, error: Some(error), duration_ms: 0, turns: 0, cost_usd: 0.0, input_tokens: 0, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0 }
}

/// Reads Slack once, for messages since the last run, and keeps what it found.
fn collect(app: &AppHandle) {
    let aide = app.state::<Aide>();
    if aide.running.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = app.emit(COLLECTING_EVENT, ());
    let at = now();
    let run = match dir(app) {
        Some(dir) => collect_in(&dir, at),
        None => (Vec::new(), failed_run(at, "no data folder".to_owned())),
    };
    let (items, run) = run;
    if let Some(dir) = dir(app) {
        let _guard = aide.file.lock().unwrap();
        append_lines(&dir.join("items.jsonl"), &items);
        append_lines(&dir.join("runs.jsonl"), std::slice::from_ref(&run));
    }
    aide.running.store(false, Ordering::SeqCst);
    let _ = app.emit(COLLECTED_EVENT, Collected { items, run });
}

fn collect_in(dir: &Path, at: u64) -> (Vec<Item>, Run) {
    let last: Vec<Run> = read_lines(&dir.join("runs.jsonl"));
    let since = last.iter().rev().find(|run| run.error.is_none()).map_or(at - FIRST_LOOKBACK.as_secs(), |run| run.at);
    let prompt = SLACK_PROMPT.replace("{since_unix}", &since.to_string()).replace("{since}", &iso(since));
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/zsh".into());
    let script = format!("exec claude -p \"$QUAS_AIDE_PROMPT\" --output-format json --allowedTools {}", SLACK_TOOLS.join(" "));
    let child = Command::new(shell)
        .args(["-l", "-c", &script])
        .current_dir(dir)
        .env("QUAS_AIDE_PROMPT", prompt)
        .env_remove("CLAUDECODE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return (Vec::new(), failed_run(at, "could not start claude".to_owned())) };
    // Stopped when it runs too long, so the next run is not held up.
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > RUN_LIMIT => {
                let _ = child.kill();
                return (Vec::new(), failed_run(at, "took too long".to_owned()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(500)),
            Err(error) => return (Vec::new(), failed_run(at, error.to_string())),
        }
    }
    let mut output = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = std::io::Read::read_to_string(&mut stdout, &mut output);
    }
    let Ok(result) = serde_json::from_str::<Value>(output.trim()) else {
        return (Vec::new(), failed_run(at, format!("unreadable output: {}", output.chars().take(200).collect::<String>())));
    };
    let mut run = run_from(at, &result);
    if run.error.is_some() {
        return (Vec::new(), run);
    }
    match items_in(result["result"].as_str().unwrap_or_default()) {
        Ok(items) => {
            run.found = items.len();
            (items, run)
        }
        Err(error) => {
            run.error = Some(error);
            (Vec::new(), run)
        }
    }
}

/// How long to wait after `runs`: ten minutes, doubled for each run in a
/// row at the end that found nothing or failed, up to thirty.
fn wait_after(runs: &[Run]) -> Duration {
    let empty = runs.iter().rev().take_while(|run| run.found == 0).count() as u32;
    GATHER_EVERY.saturating_mul(2u32.saturating_pow(empty.min(8))).min(GATHER_MOST)
}

/// When the next run is, in Unix seconds: now when there never was one.
fn next_at(runs: &[Run]) -> u64 {
    runs.last().map_or(0, |run| run.at + wait_after(runs).as_secs())
}

/// Reads Slack for as long as the app runs, counting from the last run kept,
/// so restarting the app does not run it again early.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || loop {
        let runs = dir(&app).map(|dir| read_lines::<Run>(&dir.join("runs.jsonl"))).unwrap_or_default();
        if now() >= next_at(&runs) {
            collect(&app);
        }
        std::thread::sleep(Duration::from_secs(30));
    });
}

/// Gathers now, as the user asked.
#[tauri::command]
pub async fn aide_collect(app: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || collect(&app)).await;
}

/// What Aide gathered and its runs, the latest last, whether one runs now,
/// and when the next one does, in Unix seconds.
#[tauri::command]
pub fn aide_read(app: AppHandle, aide: State<Aide>) -> (Vec<Item>, Vec<Run>, bool, u64) {
    let Some(dir) = dir(&app) else { return (Vec::new(), Vec::new(), false, 0) };
    let _guard = aide.file.lock().unwrap();
    let runs: Vec<Run> = read_lines(&dir.join("runs.jsonl"));
    let next = next_at(&runs);
    (read_lines(&dir.join("items.jsonl")), runs, aide.running.load(Ordering::SeqCst), next)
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

    #[test]
    fn writes_unix_times_as_iso() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_795_741_389), "2026-11-27T01:03:09Z");
    }

    #[test]
    fn finds_the_list_in_the_answer() {
        let answer = "Here:\n```json\n[{\"at\":\"2026-11-27T01:03:09Z\",\"place\":\"#dev\",\"from\":\"Flora\",\"summary\":\"Deploy Monday\"}]\n```";
        let items = items_in(answer).unwrap();
        assert_eq!(items[0].from, "Flora");
        assert_eq!(items[0].link, "");
        assert_eq!(items_in("[]").unwrap(), Vec::<Item>::new());
        assert!(items_in("nothing").is_err());
    }

    #[test]
    fn backs_off_while_runs_find_nothing() {
        let run = |at, found| Run { found, ..failed_run(at, String::new()) };
        let minutes = |runs: &[Run]| wait_after(runs).as_secs() / 60;
        assert_eq!(minutes(&[run(0, 2)]), 10);
        assert_eq!(minutes(&[run(0, 2), run(1, 0)]), 20);
        assert_eq!(minutes(&[run(0, 0), run(1, 0)]), 30);
        assert_eq!(minutes(&vec![run(0, 0); 12]), 30);
        assert_eq!(minutes(&[run(0, 0), run(1, 3)]), 10);
        assert_eq!(next_at(&[run(100, 0)]), 100 + 20 * 60);
        assert_eq!(next_at(&[]), 0);
    }

    #[test]
    fn keeps_what_a_run_cost() {
        let result = json!({ "is_error": false, "duration_ms": 4200, "num_turns": 3, "total_cost_usd": 0.05, "result": "[]",
            "usage": { "input_tokens": 10, "output_tokens": 200, "cache_read_input_tokens": 3000, "cache_creation_input_tokens": 500 } });
        let run = run_from(7, &result);
        assert_eq!((run.at, run.turns, run.input_tokens, run.output_tokens, run.cache_read_tokens, run.cache_write_tokens), (7, 3, 10, 200, 3000, 500));
        assert!(run.error.is_none() && (run.cost_usd - 0.05).abs() < 1e-9);
        assert!(run_from(7, &json!({ "is_error": true, "result": "limit" })).error.is_some());
    }
}
