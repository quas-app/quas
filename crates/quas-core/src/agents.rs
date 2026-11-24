//! Coding agents a tab can run, described as data so more can be added
//! without touching the code that launches them (docs/decisions/0007-agents-as-data.md).

use serde::Serialize;

/// A coding agent: a program run in a tab, inside the user's login shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Agent {
    /// Stable id, used in settings and between the app's layers.
    pub id: &'static str,
    /// Name shown to the user.
    pub name: &'static str,
    /// Program and arguments, as typed in a shell.
    pub command: &'static [&'static str],
    /// Whether `quas hook install` makes it report its status (F4).
    pub reports_status: bool,
}

/// The agents Quas knows. The first is the one a workspace starts with.
/// Others, such as Codex, are added here as entries of their own.
pub const BUILT_IN: &[Agent] = &[
    Agent {
        id: "claude",
        name: "Claude Code",
        command: &["claude"],
        reports_status: true,
    },
];

pub fn find(id: &str) -> Option<&'static Agent> {
    BUILT_IN.iter().find(|agent| agent.id == id)
}

/// The agent a workspace's first tab runs.
pub fn default() -> &'static Agent {
    &BUILT_IN[0]
}

impl Agent {
    /// A shell script that runs the agent and, when it fails, keeps the
    /// terminal open with the reason until Enter is pressed. A clean exit,
    /// such as `/exit`, ends the script at once, so its tab closes.
    pub fn script(&self) -> String {
        let command: Vec<String> = self.command.iter().map(|word| quote(word)).collect();
        format!(
            "{command}; code=$?; [ $code -eq 0 ] || {{ printf '\\n[%s exited with code %s. Press Enter to close.]' {name} $code; read -r _; }}",
            command = command.join(" "),
            name = quote(self.name),
        )
    }
}

/// Quotes a word for a POSIX shell.
fn quote(word: &str) -> String {
    if !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:@".contains(c)) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        for (index, agent) in BUILT_IN.iter().enumerate() {
            assert!(BUILT_IN[index + 1..].iter().all(|other| other.id != agent.id), "{}", agent.id);
        }
    }

    #[test]
    fn workspaces_start_with_claude_code() {
        assert_eq!(default().id, "claude");
    }

    #[test]
    fn the_script_runs_the_agent_and_waits_only_on_failure() {
        let script = find("claude").unwrap().script();
        assert!(script.starts_with("claude; code=$?;"), "{script}");
        assert!(script.contains("'Claude Code'"), "{script}");
    }

    #[test]
    fn quoting_protects_shell_characters() {
        assert_eq!(quote("claude"), "claude");
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("it's"), r"'it'\''s'");
    }
}
