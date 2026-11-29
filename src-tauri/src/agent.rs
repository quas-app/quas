//! Tells the page what agents' hooks report (F4, F22-4).
//!
//! Hooks running in a tab's terminal report to quasd, naming the tab's id,
//! and quasd passes each report to the app (F43-9), which turns it into an
//! `agent-status` event for the page, by the terminal id the page knows.

use quas_core::hooks::{AgentStatus, HookMessage};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// Event the page listens to.
pub const STATUS_EVENT: &str = "agent-status";

#[derive(Clone, Serialize)]
struct StatusPayload {
    /// The page's terminal id, when the tab is shown (F49-1).
    terminal: Option<u32>,
    /// The tab's own id, which quasd runs its program under (F20-9).
    key: String,
    status: AgentStatus,
    /// The hook event, which tells a turn ending from a session starting (F47-1).
    event: String,
    /// What the event is about, in one line (F47-9).
    detail: Option<String>,
    /// The same, whole, for the notification's popup (F47-12).
    text: Option<String>,
    /// The agent's session, kept so its tab can resume it (F20).
    session: Option<String>,
}

/// Tells the page what an agent's hook reported for terminal `terminal`.
pub fn emit(app: &AppHandle, terminal: Option<u32>, message: HookMessage) {
    let Some(status) = message.status() else { return };
    let HookMessage { terminal: key, event, session, detail, text } = message;
    let _ = app.emit(STATUS_EVENT, StatusPayload { terminal, key, status, event, detail, text, session });
}
