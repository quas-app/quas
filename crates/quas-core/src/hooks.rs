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

/// `$CLAUDE_CONFIG_DIR/settings.json`, or `~/.claude/settings.json`.
pub fn settings_path() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty()) {
        return Ok(Path::new(&dir).join("settings.json"));
    }
    let home = std::env::var_os("HOME").ok_or_else(|| Error::new("HOME is not set"))?;
    Ok(Path::new(&home).join(".claude").join("settings.json"))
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
    let command = hook_command(quas);
    for (event, matcher) in EVENTS {
        let mut group = Map::new();
        if let Some(matcher) = matcher {
            group.insert("matcher".into(), json!(matcher));
        }
        group.insert("hooks".into(), json!([{ "type": "command", "command": command, "async": true }]));
        let groups = hooks
            .entry(*event)
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| Error::new(format!("hooks.{event} in {} is not an array", settings.display())))?;
        groups.push(Value::Object(group));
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
    };
    let mut line = serde_json::to_string(&message).map_err(|error| Error::new(error.to_string()))?;
    line.push('\n');
    let mut stream = UnixStream::connect(socket).map_err(|error| io_error(socket, error))?;
    stream.set_write_timeout(Some(SEND_TIMEOUT)).map_err(|error| io_error(socket, error))?;
    stream.write_all(line.as_bytes()).map_err(|error| io_error(socket, error))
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
        }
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
}
