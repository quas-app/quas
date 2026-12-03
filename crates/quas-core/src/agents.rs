//! Coding agents a tab can run, described as data so more can be added
//! without touching the code that launches them (docs/decisions/0007-agents-as-data.md).

use serde::Serialize;

use crate::hooks;
use crate::shell::quote;

/// A coding agent: a program run in a tab, inside the user's login shell.
#[derive(Debug, Clone, Serialize)]
pub struct Agent {
    /// Stable id, used in settings and between the app's layers.
    pub id: &'static str,
    /// Name shown to the user.
    pub name: &'static str,
    /// Program and arguments, as typed in a shell.
    pub command: &'static [&'static str],
    /// Whether `quas hook install` makes it report its status (F4).
    pub reports_status: bool,
    /// How the agent keeps sessions, so its tabs continue them (F20, F22);
    /// None when it keeps none Quas can use.
    #[serde(skip)]
    pub sessions: Option<Sessions>,
    /// Arguments that, followed by settings JSON, give it Quas's status hooks
    /// for one run (F22); empty when it takes none.
    #[serde(skip)]
    pub hook_settings: &'static [&'static str],
}

/// How an agent starts and resumes sessions with ids Quas chooses.
#[derive(Debug, Clone, Copy)]
pub struct Sessions {
    /// Arguments that, followed by an id, start a new session with that id.
    pub start: &'static [&'static str],
    /// Arguments that, followed by an id, resume that session.
    pub resume: &'static [&'static str],
    /// Whether the session has a conversation to resume.
    pub has_conversation: fn(&str) -> bool,
    /// Arguments that, followed by a name, name a new session; empty when
    /// the agent names none.
    pub name: &'static [&'static str],
}

/// How a tab's agent starts with a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session<'a> {
    /// A new session with this id.
    Start(&'a str),
    /// The session with this id, continuing its conversation.
    Resume(&'a str),
}

/// The agents Quas knows. The first is the one a workspace starts with.
/// Others, such as Codex, are added here as entries of their own.
pub const BUILT_IN: &[Agent] = &[
    Agent {
        id: "claude",
        name: "Claude Code",
        command: &["claude"],
        reports_status: true,
        sessions: Some(Sessions {
            start: &["--session-id"],
            resume: &["--resume"],
            has_conversation: hooks::has_conversation,
            name: &["--name"],
        }),
        hook_settings: &["--settings"],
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
    /// How a tab with session `id` starts the agent: resuming it when it has
    /// a conversation, else starting it anew, since resuming a session with
    /// no conversation fails (F22-3). None when the agent keeps no sessions
    /// or `id` is not one Quas could have chosen.
    pub fn session<'a>(&self, id: &'a str) -> Option<Session<'a>> {
        let sessions = self.sessions?;
        if !is_session_id(id) {
            return None;
        }
        Some(if (sessions.has_conversation)(id) { Session::Resume(id) } else { Session::Start(id) })
    }

    /// A shell script that runs the agent with `session`, named `name` when
    /// it starts anew, and `hooks`, the settings JSON of
    /// [`hooks::settings_json`], when given and the agent takes them. When the agent fails, the script keeps the terminal open
    /// with the reason until Enter is pressed. A clean exit, such as `/exit`,
    /// ends the script at once, so its tab closes.
    pub fn script(&self, session: Option<Session>, name: Option<&str>, hooks: Option<&str>) -> String {
        let mut words: Vec<&str> = self.command.to_vec();
        if let (Some(session), Some(sessions)) = (session, self.sessions) {
            let (arguments, id) = match session {
                Session::Start(id) => (sessions.start, id),
                Session::Resume(id) => (sessions.resume, id),
            };
            words.extend(arguments);
            words.push(id);
            // A resumed session keeps the name it had.
            if let (Session::Start(_), Some(name)) = (session, name.filter(|name| !name.is_empty() && !sessions.name.is_empty())) {
                words.extend(sessions.name);
                words.push(name);
            }
        }
        if let Some(hooks) = hooks.filter(|_| !self.hook_settings.is_empty()) {
            words.extend(self.hook_settings);
            words.push(hooks);
        }
        let command: Vec<String> = words.iter().map(|word| quote(word)).collect();
        format!(
            "{command}; code=$?; [ $code -eq 0 ] || {{ printf '\\n[%s exited with code %s. Press Enter to close.]' {name} $code; read -r _; }}",
            command = command.join(" "),
            name = quote(self.name),
        )
    }
}

/// Whether `id` looks like a session id: letters, digits and dashes, such
/// as a UUID. It also names a file, so nothing else is let through.
pub fn is_session_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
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

    /// Claude Code, finding a conversation for exactly the session `with`.
    fn claude_with(with: fn(&str) -> bool) -> Agent {
        let mut agent = find("claude").unwrap().clone();
        agent.sessions.as_mut().unwrap().has_conversation = with;
        agent
    }

    #[test]
    fn the_script_runs_the_agent_and_waits_only_on_failure() {
        let script = find("claude").unwrap().script(None, None, None);
        assert!(script.starts_with("claude; code=$?;"), "{script}");
        assert!(script.contains("'Claude Code'"), "{script}");
    }

    #[test]
    fn a_session_with_a_conversation_is_resumed_and_one_without_is_started() {
        let claude = claude_with(|id| id == "4f2a-9c");
        assert_eq!(claude.session("4f2a-9c"), Some(Session::Resume("4f2a-9c")));
        assert_eq!(claude.session("77aa"), Some(Session::Start("77aa")));
        let script = claude.script(claude.session("4f2a-9c"), None, None);
        assert!(script.starts_with("claude --resume 4f2a-9c; code=$?;"), "{script}");
        let script = claude.script(claude.session("77aa"), None, None);
        assert!(script.starts_with("claude --session-id 77aa; code=$?;"), "{script}");
    }

    #[test]
    fn only_ids_that_could_be_chosen_are_used() {
        let claude = claude_with(|_| true);
        for odd in ["", "a b; rm", "../x", "x/y"] {
            assert_eq!(claude.session(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_new_session_is_named_and_a_resumed_one_keeps_its_name() {
        let claude = claude_with(|id| id == "4f2a-9c");
        let script = claude.script(claude.session("77aa"), Some("subito's products"), None);
        assert!(script.starts_with(r#"claude --session-id 77aa --name 'subito'\''s products'; code=$?;"#), "{script}");
        let script = claude.script(claude.session("4f2a-9c"), Some("x"), None);
        assert!(script.starts_with("claude --resume 4f2a-9c; code=$?;"), "{script}");
    }

    #[test]
    fn hooks_are_passed_as_settings_quoted() {
        let claude = find("claude").unwrap();
        let script = claude.script(Some(Session::Start("77aa")), None, Some(r#"{"hooks":{}}"#));
        assert!(script.starts_with(r#"claude --session-id 77aa --settings '{"hooks":{}}'; code=$?;"#), "{script}");
    }
}
