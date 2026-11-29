//! Claude Code hooks that report agent status to Quas.
//!
//! Quas adds one command hook per event to the user's Claude Code settings.
//! The command does nothing unless it runs inside a Quas terminal, which sets
//! [`SOCKET_ENV`] and [`TERMINAL_ENV`]. There it runs `quas hook`, which
//! forwards the event to the app as one JSON line on a Unix socket. The
//! format is described in `docs/formats/agent-hooks.md`.

use std::fs;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{Error, Result};

/// Unix socket the app listens on, set in every Quas terminal.
pub const SOCKET_ENV: &str = "QUAS_HOOK_SOCKET";
/// Id of the Quas terminal, set in every Quas terminal.
pub const TERMINAL_ENV: &str = "QUAS_TERMINAL_ID";

/// Ends every hook command Quas installs, so Quas finds its own entries.
pub const MARKER: &str = "# quas-hook";

/// Notifications that mean the agent waits for the user.
const WAITING_NOTIFICATIONS: &str = "permission_prompt|elicitation_dialog|agent_needs_input";

/// The events Quas listens to, with the matcher each one needs.
pub const EVENTS: &[(&str, Option<&str>)] = &[
    ("SessionStart", None),
    ("UserPromptSubmit", None),
    ("PostToolUse", None),
    ("PermissionRequest", None),
    ("Notification", Some(WAITING_NOTIFICATIONS)),
    ("Stop", None),
    ("StopFailure", None),
    ("SessionEnd", None),
];

const SEND_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AgentStatus {
    /// Working on a prompt.
    Working,
    /// Waiting for a permission decision or an answer.
    NeedsInput,
    /// Finished its turn; the next prompt is the user's.
    Done,
    /// No agent session.
    None,
}

/// One message from `quas hook` to the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookMessage {
    pub terminal: String,
    pub event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// What the event is about, in one line, for notifications (F47-9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The same, whole, for the notification's popup (F47-12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl HookMessage {
    /// The status this event leaves the agent in, if it changes it.
    pub fn status(&self) -> Option<AgentStatus> {
        match self.event.as_str() {
            "UserPromptSubmit" | "PostToolUse" => Some(AgentStatus::Working),
            "PermissionRequest" | "Notification" => Some(AgentStatus::NeedsInput),
            "Stop" | "StopFailure" | "SessionStart" => Some(AgentStatus::Done),
            "SessionEnd" => Some(AgentStatus::None),
            _ => None,
        }
    }
}

/// Claude Code's configuration directory: `$CLAUDE_CONFIG_DIR`, or `~/.claude`.
pub fn config_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let home = std::env::var_os("HOME").ok_or_else(|| Error::new("HOME is not set"))?;
    Ok(Path::new(&home).join(".claude"))
}

/// `$CLAUDE_CONFIG_DIR/settings.json`, or `~/.claude/settings.json`.
pub fn settings_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("settings.json"))
}

/// Whether Claude Code has a conversation for session `id`: its transcript,
/// `projects/<directory>/<id>.jsonl` in the configuration directory, exists
/// (docs/decisions/0010-hooks-passed-at-launch.md).
pub fn has_conversation(id: &str) -> bool {
    config_dir().is_ok_and(|dir| has_transcript(&dir, id))
}

fn has_transcript(config: &Path, id: &str) -> bool {
    let Ok(projects) = fs::read_dir(config.join("projects")) else {
        return false;
    };
    let file = format!("{id}.jsonl");
    projects.flatten().any(|project| project.path().join(&file).is_file())
}

/// Quas's settings for an agent to take with one run (F22): its status
/// line, which passes Claude's usage on (F51), and, with `with_hooks`, its
/// hooks, instead of from the user's settings: `{"statusLine": ..., "hooks": {...}}`.
pub fn settings_json(quas: &Path, with_hooks: bool) -> String {
    let mut settings = Map::new();
    settings.insert("statusLine".to_owned(), json!({ "type": "command", "command": status_line_command(quas) }));
    if with_hooks {
        settings.insert("hooks".to_owned(), Value::Object(hook_groups(quas)));
    }
    Value::Object(settings).to_string()
}

/// Variable with the status line command the user set, which Quas's status
/// line runs after it, so it still shows (F51-2).
pub const STATUS_LINE_NEXT_ENV: &str = "QUAS_STATUS_LINE_NEXT";
/// The event name Claude's usage is passed on under, as no hook is named.
pub const USAGE_EVENT: &str = "QuasUsage";

/// The status line command an agent tab runs: `quas status-line`.
pub fn status_line_command(quas: &Path) -> String {
    let quoted = quas.to_string_lossy().replace('\'', r"'\''");
    format!("'{quoted}' status-line")
}

/// The status line command in the user's settings, if one is set.
pub fn user_status_line() -> Option<String> {
    let settings = read_settings(&settings_path().ok()?).ok()?;
    let line = settings.get("statusLine")?;
    (line.get("type")?.as_str()? == "command").then(|| line.get("command")?.as_str().map(str::to_owned))?
}

/// Passes on Claude's usage limits in what Claude Code gives its status
/// line (F51-1): `rate_limits`, sent as event [`USAGE_EVENT`] with the
/// limits as its text. Does nothing outside a Quas terminal or without them.
pub fn forward_usage(stdin: &str, socket: Option<&Path>, terminal: Option<&str>) -> Result<()> {
    let (Some(socket), Some(terminal)) = (socket, terminal) else {
        return Ok(());
    };
    let Some(limits) = serde_json::from_str::<Value>(stdin).ok().and_then(|input| input.get("rate_limits").cloned()).filter(|limits| !limits.is_null()) else {
        return Ok(());
    };
    let message = HookMessage { terminal: terminal.to_owned(), event: USAGE_EVENT.to_owned(), session: None, detail: None, text: Some(limits.to_string()) };
    send(socket, &message)
}

fn send(socket: &Path, message: &HookMessage) -> Result<()> {
    let mut line = serde_json::to_string(message).map_err(|error| Error::new(error.to_string()))?;
    line.push('\n');
    let mut stream = UnixStream::connect(socket).map_err(|error| io_error(socket, error))?;
    stream.set_write_timeout(Some(SEND_TIMEOUT)).map_err(|error| io_error(socket, error))?;
    stream.write_all(line.as_bytes()).map_err(|error| io_error(socket, error))
}

/// One matcher group running `quas` for each event, keyed by event.
fn hook_groups(quas: &Path) -> Map<String, Value> {
    let command = hook_command(quas);
    EVENTS
        .iter()
        .map(|(event, matcher)| {
            let mut group = Map::new();
            if let Some(matcher) = matcher {
                group.insert("matcher".into(), json!(matcher));
            }
            group.insert("hooks".into(), json!([{ "type": "command", "command": command, "async": true }]));
            ((*event).to_owned(), json!([group]))
        })
        .collect()
}

/// The shell command each hook runs: nothing outside a Quas terminal.
pub fn hook_command(quas: &Path) -> String {
    let quoted = quas.to_string_lossy().replace('\'', r"'\''");
    format!("[ -n \"${SOCKET_ENV}\" ] && '{quoted}' hook || true {MARKER}")
}

/// Adds Quas's hooks to the settings file, replacing any it added before.
/// Returns whether the file changed.
pub fn install(settings: &Path, quas: &Path) -> Result<bool> {
    let before = read_settings(settings)?;
    let mut after = before.clone();
    remove_ours(&mut after);
    let hooks = after
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| Error::new(format!("\"hooks\" in {} is not an object", settings.display())))?;
    for (event, ours) in hook_groups(quas) {
        let groups = hooks
            .entry(event.as_str())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| Error::new(format!("hooks.{event} in {} is not an array", settings.display())))?;
        groups.extend(ours.as_array().into_iter().flatten().cloned());
    }
    write_if_changed(settings, &before, &after)
}

/// Removes Quas's hooks and nothing else. Returns whether the file changed.
pub fn uninstall(settings: &Path) -> Result<bool> {
    if !settings.exists() {
        return Ok(false);
    }
    let before = read_settings(settings)?;
    let mut after = before.clone();
    remove_ours(&mut after);
    write_if_changed(settings, &before, &after)
}

/// Whether every event has Quas's hook.
pub fn is_installed(settings: &Path) -> Result<bool> {
    if !settings.exists() {
        return Ok(false);
    }
    let settings = read_settings(settings)?;
    let hooks = settings.get("hooks").and_then(Value::as_object);
    Ok(EVENTS.iter().all(|(event, _)| {
        hooks
            .and_then(|hooks| hooks.get(*event))
            .and_then(Value::as_array)
            .is_some_and(|groups| groups.iter().any(group_is_ours))
    }))
}

/// Forwards a hook event to the app. Does nothing outside a Quas terminal or
/// when the input is not a hook event.
pub fn forward(stdin: &str, socket: Option<&Path>, terminal: Option<&str>) -> Result<()> {
    let (Some(socket), Some(terminal)) = (socket, terminal) else {
        return Ok(());
    };
    let Ok(input) = serde_json::from_str::<Value>(stdin) else {
        return Ok(());
    };
    let Some(event) = input.get("hook_event_name").and_then(Value::as_str) else {
        return Ok(());
    };
    let message = HookMessage {
        terminal: terminal.to_owned(),
        event: event.to_owned(),
        session: input.get("session_id").and_then(Value::as_str).map(str::to_owned),
        detail: detail(&input),
        text: text(&input),
    };
    send(socket, &message)
}

/// Longest detail sent, in characters, its last one `…` when cut.
const DETAIL_CHARS: usize = 120;
/// Fields of a tool's input that tell what it acts on, the first there wins.
const TOOL_TARGETS: [&str; 7] = ["command", "file_path", "url", "pattern", "description", "query", "prompt"];

/// What a hook event is about, in one line, for its notification (F47-9):
/// the last answer for a turn ending, the message or the tool for needing
/// input, nothing for other events.
fn detail(input: &Value) -> Option<String> {
    let text = |key: &str| input.get(key).and_then(Value::as_str);
    let about = match text("hook_event_name")? {
        "Stop" | "StopFailure" => text("last_assistant_message")?.to_owned(),
        "Notification" => text("message")?.to_owned(),
        "PermissionRequest" => {
            let tool = text("tool_name")?;
            let tool_input = input.get("tool_input");
            let target = TOOL_TARGETS.iter().find_map(|key| tool_input?.get(key)?.as_str().map(first_line));
            match target {
                Some(target) if !target.is_empty() => format!("{tool}: {target}"),
                _ => tool.to_owned(),
            }
        }
        _ => return None,
    };
    let line = first_line(&about);
    (!line.is_empty()).then(|| cut(line, DETAIL_CHARS))
}

/// Longest text sent, in characters, its last one `…` when cut.
const TEXT_CHARS: usize = 4000;

/// What a hook event is about, whole, for its notification's popup
/// (F47-12): the whole last answer, the whole message, or the tool with
/// what it acts on, or its whole input, on the lines after it.
fn text(input: &Value) -> Option<String> {
    let field = |key: &str| input.get(key).and_then(Value::as_str);
    let whole = match field("hook_event_name")? {
        "Stop" | "StopFailure" => field("last_assistant_message")?.trim().to_owned(),
        "Notification" => field("message")?.trim().to_owned(),
        "PermissionRequest" => {
            let tool = field("tool_name")?;
            let tool_input = input.get("tool_input");
            let target = TOOL_TARGETS.iter().find_map(|key| tool_input?.get(key)?.as_str());
            match (target, tool_input) {
                (Some(target), _) if !target.trim().is_empty() => format!("{tool}\n{}", target.trim()),
                (_, Some(Value::Object(fields))) if !fields.is_empty() => {
                    format!("{tool}\n{}", serde_json::to_string(fields).unwrap_or_default())
                }
                _ => tool.to_owned(),
            }
        }
        _ => return None,
    };
    (!whole.is_empty()).then(|| cut(&whole, TEXT_CHARS))
}

/// `text` cut to `most` characters, the last one `…` when cut.
fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    text.chars().take(most - 1).chain(['…']).collect()
}

/// The first line of `text` that is not empty, trimmed.
fn first_line(text: &str) -> &str {
    text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("")
}

fn read_settings(path: &Path) -> Result<Map<String, Value>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(error) => return Err(io_error(path, error)),
    };
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(Error::new(format!("{} is not a JSON object", path.display()))),
        Err(error) => Err(Error::new(format!("{} is not valid JSON: {error}", path.display()))),
    }
}

fn write_if_changed(path: &Path, before: &Map<String, Value>, after: &Map<String, Value>) -> Result<bool> {
    if before == after {
        return Ok(false);
    }
    // Write through a symlink, as dotfiles setups use, instead of replacing it.
    let resolved = fs::canonicalize(path).ok();
    let path = resolved.as_deref().unwrap_or(path);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|error| io_error(dir, error))?;
    }
    let mut text = serde_json::to_string_pretty(after).map_err(|error| Error::new(error.to_string()))?;
    text.push('\n');
    // Write a sibling file and rename it, so the settings are never half written.
    let temporary = path.with_extension("json.quas-tmp");
    fs::write(&temporary, text).map_err(|error| io_error(&temporary, error))?;
    if let Ok(metadata) = fs::metadata(path) {
        let _ = fs::set_permissions(&temporary, metadata.permissions());
    }
    fs::rename(&temporary, path).map_err(|error| io_error(path, error))?;
    Ok(true)
}

/// Removes every hook Quas added, then any group, event or `hooks` object
/// that became empty by it. Containers that were empty before stay.
fn remove_ours(settings: &mut Map<String, Value>) {
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    let mut emptied_events = Vec::new();
    for (event, groups) in hooks.iter_mut() {
        let Some(groups) = groups.as_array_mut() else { continue };
        let had_ours = groups.iter().any(group_is_ours);
        groups.retain_mut(|group| {
            if !group_is_ours(group) {
                return true;
            }
            let Some(entries) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            entries.retain(|entry| !entry_is_ours(entry));
            !entries.is_empty()
        });
        if had_ours && groups.is_empty() {
            emptied_events.push(event.clone());
        }
    }
    let had_events = !hooks.is_empty();
    for event in emptied_events {
        hooks.remove(&event);
    }
    if had_events && hooks.is_empty() {
        settings.remove("hooks");
    }
}

/// Whether a matcher group holds one of Quas's hooks.
fn group_is_ours(group: &Value) -> bool {
    group
        .get("hooks")
        .and_then(Value::as_array)
        .is_some_and(|entries| entries.iter().any(entry_is_ours))
}

fn entry_is_ours(entry: &Value) -> bool {
    entry.get("command").and_then(Value::as_str).is_some_and(|command| command.ends_with(MARKER))
}

fn io_error(path: &Path, error: std::io::Error) -> Error {
    Error::new(format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(event: &str) -> HookMessage {
        HookMessage {
            terminal: "1".into(),
            event: event.into(),
            session: None,
            detail: None,
            text: None,
        }
    }

    fn input(json: &str) -> Value {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_turn_ending_is_about_the_first_line_of_the_last_answer() {
        let stop = input(r#"{"hook_event_name":"Stop","last_assistant_message":"\n  Tests pass.  \nMore after."}"#);
        assert_eq!(detail(&stop).as_deref(), Some("Tests pass."));
        let failure = input(r#"{"hook_event_name":"StopFailure","last_assistant_message":"It broke"}"#);
        assert_eq!(detail(&failure).as_deref(), Some("It broke"));
        assert_eq!(detail(&input(r#"{"hook_event_name":"Stop"}"#)), None);
    }

    #[test]
    fn needing_input_is_about_the_message_or_the_tool() {
        let notification = input(r#"{"hook_event_name":"Notification","message":"Claude needs your permission to use Bash"}"#);
        assert_eq!(detail(&notification).as_deref(), Some("Claude needs your permission to use Bash"));
        let bash = input(r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"description":"Run tests","command":"npm test\nnpm run lint"}}"#);
        assert_eq!(detail(&bash).as_deref(), Some("Bash: npm test"));
        let edit = input(r#"{"hook_event_name":"PermissionRequest","tool_name":"Edit","tool_input":{"file_path":"/a/b.rs"}}"#);
        assert_eq!(detail(&edit).as_deref(), Some("Edit: /a/b.rs"));
        let other = input(r#"{"hook_event_name":"PermissionRequest","tool_name":"Mystery","tool_input":{"n":1}}"#);
        assert_eq!(detail(&other).as_deref(), Some("Mystery"));
        assert_eq!(detail(&input(r#"{"hook_event_name":"UserPromptSubmit","prompt":"hi"}"#)), None);
    }

    #[test]
    fn the_text_is_the_whole_answer_or_the_tool_with_its_input() {
        let stop = input(r#"{"hook_event_name":"Stop","last_assistant_message":"\nTests pass.\n\nThe failing case was X."}"#);
        assert_eq!(text(&stop).as_deref(), Some("Tests pass.\n\nThe failing case was X."));
        let bash = input(r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"npm test\nnpm run lint"}}"#);
        assert_eq!(text(&bash).as_deref(), Some("Bash\nnpm test\nnpm run lint"));
        let other = input(r#"{"hook_event_name":"PermissionRequest","tool_name":"Mystery","tool_input":{"n":1}}"#);
        assert_eq!(text(&other).as_deref(), Some("Mystery\n{\"n\":1}"));
        assert_eq!(text(&input(r#"{"hook_event_name":"SessionStart"}"#)), None);
        let long = format!(r#"{{"hook_event_name":"Stop","last_assistant_message":"{}"}}"#, "a".repeat(5000));
        let cut = text(&input(&long)).unwrap();
        assert_eq!(cut.chars().count(), 4000);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn a_detail_is_cut_to_120_characters() {
        let long = format!(r#"{{"hook_event_name":"Notification","message":"{}"}}"#, "가".repeat(130));
        let cut = detail(&input(&long)).unwrap();
        assert_eq!(cut.chars().count(), 120);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn events_map_to_statuses() {
        assert_eq!(message("UserPromptSubmit").status(), Some(AgentStatus::Working));
        assert_eq!(message("PostToolUse").status(), Some(AgentStatus::Working));
        assert_eq!(message("PermissionRequest").status(), Some(AgentStatus::NeedsInput));
        assert_eq!(message("Notification").status(), Some(AgentStatus::NeedsInput));
        assert_eq!(message("Stop").status(), Some(AgentStatus::Done));
        assert_eq!(message("SessionEnd").status(), Some(AgentStatus::None));
        assert_eq!(message("PreCompact").status(), None);
    }

    #[test]
    fn every_installed_event_has_a_status() {
        for (event, _) in EVENTS {
            assert!(message(event).status().is_some(), "{event}");
        }
    }

    #[test]
    fn the_command_quotes_the_path() {
        assert_eq!(
            hook_command(Path::new("/a b/it's/quas")),
            r#"[ -n "$QUAS_HOOK_SOCKET" ] && '/a b/it'\''s/quas' hook || true # quas-hook"#
        );
    }

    #[test]
    fn settings_json_has_the_status_line_and_without_hooks_none() {
        let settings: Value = serde_json::from_str(&settings_json(Path::new("/a b/quas-app"), false)).unwrap();
        assert_eq!(settings["statusLine"]["type"], "command");
        assert_eq!(settings["statusLine"]["command"], "'/a b/quas-app' status-line");
        assert!(settings.get("hooks").is_none());
    }

    #[test]
    fn usage_is_passed_on_from_the_status_line_input() {
        let dir = std::env::temp_dir().join(format!("quas-usage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("s");
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let input = r#"{"model":{},"rate_limits":{"five_hour":{"used_percentage":42,"resets_at":"2026-11-29T10:00:00Z"}}}"#;
        forward_usage(input, Some(&socket), Some("tab")).unwrap();
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(stream), &mut line).unwrap();
        let message: HookMessage = serde_json::from_str(&line).unwrap();
        assert_eq!((message.terminal.as_str(), message.event.as_str()), ("tab", USAGE_EVENT));
        let limits: Value = serde_json::from_str(message.text.as_deref().unwrap()).unwrap();
        assert_eq!(limits["five_hour"]["used_percentage"], 42);
        // Without limits, or outside Quas, nothing is sent.
        forward_usage(r#"{"rate_limits":null}"#, Some(&socket), Some("tab")).unwrap();
        forward_usage(input, None, Some("tab")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_json_has_the_installed_hooks() {
        let settings: Value = serde_json::from_str(&settings_json(Path::new("/app/quas-app"), true)).unwrap();
        let hooks = settings["hooks"].as_object().unwrap();
        assert_eq!(hooks.len(), EVENTS.len());
        let notification = &hooks["Notification"][0];
        assert_eq!(notification["matcher"], WAITING_NOTIFICATIONS);
        assert_eq!(notification["hooks"][0]["command"], hook_command(Path::new("/app/quas-app")));
        assert_eq!(notification["hooks"][0]["async"], true);
    }

    #[test]
    fn a_conversation_is_a_transcript_in_any_project() {
        let config = std::env::temp_dir().join(format!("quas-transcripts-{}", std::process::id()));
        let _ = fs::remove_dir_all(&config);
        assert!(!has_transcript(&config, "4f2a"));
        fs::create_dir_all(config.join("projects/-Users-me-work")).unwrap();
        fs::write(config.join("projects/-Users-me-work/4f2a.jsonl"), "{}\n").unwrap();
        assert!(has_transcript(&config, "4f2a"));
        assert!(!has_transcript(&config, "77aa"));
        fs::remove_dir_all(&config).unwrap();
    }
}
