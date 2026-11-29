//! Claude's usage limits (F51-5), asked of Claude Code every few minutes:
//! a `claude -p` that takes control requests on stdin answers `get_usage`
//! with the plan's limits, as `/usage` shows them, without running a model,
//! so asking costs nothing. Agents' status lines pass them on too (F51-1).

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter};

/// How often the limits are asked for.
const EVERY: Duration = Duration::from_secs(5 * 60);
/// How long one asking may take.
const LIMIT: Duration = Duration::from_secs(30);

/// The command line: control requests in, events out, nothing kept and no
/// MCP servers started, since no model runs.
const SCRIPT: &str = "exec claude -p --input-format stream-json --output-format stream-json --verbose --no-session-persistence --strict-mcp-config";

/// The control requests asked, a line each: initialize, then the usage
/// without the scan of local transcripts, which a meter does not need.
fn requests() -> String {
    let initialize = json!({ "type": "control_request", "request_id": "init", "request": { "subtype": "initialize" } });
    let usage = json!({ "type": "control_request", "request_id": "usage", "request": { "subtype": "get_usage", "skip_behaviors": true } });
    format!("{initialize}\n{usage}\n")
}

/// The limits in a `get_usage` answer, as the status line passes them
/// (F51-1): each with `used_percentage` and `resets_at`.
fn limits(line: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(line).ok()?;
    if value["type"] != "control_response" || value["response"]["request_id"] != "usage" {
        return None;
    }
    let limits = &value["response"]["response"]["rate_limits"];
    let limit = |name: &str| {
        let limit = &limits[name];
        let used = limit["utilization"].as_f64()?;
        Some(json!({ "used_percentage": used, "resets_at": limit["resets_at"] }))
    };
    let (five_hour, seven_day) = (limit("five_hour"), limit("seven_day"));
    (five_hour.is_some() || seven_day.is_some()).then(|| json!({ "five_hour": five_hour, "seven_day": seven_day }))
}

/// Asks Claude Code once; None when it does not answer in time.
fn ask() -> Option<Value> {
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/zsh".into());
    let mut child = Command::new(shell)
        .args(["-l", "-c", SCRIPT])
        .current_dir(std::env::temp_dir())
        .env_remove("CLAUDECODE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(found) = limits(&line) {
                let _ = sender.send(found);
                return;
            }
        }
    });
    let _ = stdin.write_all(requests().as_bytes());
    let _ = stdin.flush();
    let found = receiver.recv_timeout(LIMIT).ok();
    let _ = child.kill();
    let _ = child.wait();
    found
}

/// Asks for the limits now and every few minutes, for as long as the app runs.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || loop {
        if let Some(limits) = ask() {
            let _ = app.emit("claude-usage", limits);
        }
        std::thread::sleep(EVERY);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_initialize_then_the_usage_without_behaviors() {
        let lines: Vec<Value> = requests().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines[0]["request"]["subtype"], "initialize");
        assert_eq!(lines[1]["request"]["subtype"], "get_usage");
        assert_eq!(lines[1]["request"]["skip_behaviors"], true);
    }

    #[test]
    fn reads_the_limits_as_the_status_line_gives_them() {
        let answer = json!({ "type": "control_response", "response": { "request_id": "usage", "subtype": "success", "response": { "rate_limits": {
            "five_hour": { "utilization": 12, "resets_at": "2026-11-29T19:10:00+00:00" },
            "seven_day": { "utilization": 84, "resets_at": "2026-11-30T02:00:00+00:00" } } } } });
        let found = limits(&answer.to_string()).unwrap();
        assert_eq!(found["five_hour"]["used_percentage"], 12.0);
        assert_eq!(found["seven_day"]["resets_at"], "2026-11-30T02:00:00+00:00");
        assert!(limits(&json!({ "type": "control_response", "response": { "request_id": "init" } }).to_string()).is_none());
        assert!(limits(&json!({ "type": "system" }).to_string()).is_none());
        let none = json!({ "type": "control_response", "response": { "request_id": "usage", "response": { "rate_limits": { "five_hour": null } } } });
        assert!(limits(&none.to_string()).is_none());
    }
}
