//! Slack through Socket Mode (ADR 0017): a Slack app of the user's own pushes
//! the messages the user can see over a WebSocket; rules, not a model, keep
//! those that need the user, which become Aide items at once (F50-11). Its
//! two tokens live in the Keychain.

use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::aide;

/// The Keychain service both tokens are kept under, by account `app` or `user`.
const KEYCHAIN_SERVICE: &str = "Quas Slack";
/// The file of threads the user posted in, by `channel:thread_ts`.
const THREADS_FILE: &str = "slack-threads.json";
/// The file of channels whose `@here` and `@channel` count, by channel id.
const FOLLOW_FILE: &str = "slack-follow.json";

#[derive(Default)]
pub struct Slack {
    connected: AtomicBool,
    /// Who Slack is read as, by name, and in which workspace, once connected.
    user: Mutex<Option<String>>,
    team: Mutex<Option<String>>,
    /// Bumped on every new connection asked for, so an older loop ends.
    generation: AtomicU64,
    error: Mutex<Option<String>>,
    /// Since when it has not been connected, in Unix seconds; 0 while it is.
    down_since: AtomicU64,
}

#[derive(Clone, Serialize)]
pub struct Status {
    configured: bool,
    connected: bool,
    /// Who Slack is read as, by name, and the workspace's name.
    user: Option<String>,
    team: Option<String>,
    /// Why it is not connected, in a sentence.
    error: Option<String>,
    /// The same in a few words, for Aide's header.
    reason: Option<String>,
    /// Whether it mends itself (`healing`), needs the user (`user`), or is
    /// not known (`other`, which Aide treats as mending for ten minutes).
    class: Option<&'static str>,
    /// Since when it has been down, in Unix seconds.
    since: Option<u64>,
}

/// Why connecting failed: the sentence, and the token it is about, if one.
#[derive(Debug, PartialEq, Serialize)]
pub struct Refusal {
    field: Option<&'static str>,
    reason: &'static str,
    message: String,
    class: &'static str,
}

/// A Slack message kept for the user, as Aide shows it (F50-11).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Item {
    /// When it was posted, in Unix milliseconds.
    pub at: u64,
    /// Where: the channel's id and the message's `ts`, which name it once.
    pub channel: String,
    pub ts: String,
    /// The channel's name without `#`; empty for a direct message.
    pub place: String,
    /// `im`, `mpim`, `channel` or `group`.
    pub kind: String,
    pub from: String,
    /// What it says, names and links made readable.
    pub text: String,
    /// Why it needs the user, as Settings lists the rules.
    pub why: String,
    /// Its permalink.
    pub link: String,
}

/// What a failure from the Web API or the socket means to the user. Errors
/// read `method: code`, a scope Slack wanted after it (`missing_scope chat:x`).
pub fn explain(error: &str) -> Refusal {
    let (method, rest) = error.split_once(": ").unwrap_or(("", error));
    let (code, needed) = rest.split_once(' ').unwrap_or((rest, ""));
    let refused = ["invalid_auth", "not_authed", "token_revoked", "token_expired", "account_inactive", "not_allowed_token_type"];
    let refusal = |field, reason, message: String, class| Refusal { field, reason, message, class };
    match (method, code) {
        (_, "tokens_missing") => refusal(None, "tokens missing", "Slack's tokens are missing from the Keychain. Paste them again.".to_owned(), "user"),
        ("apps.connections.open", _) if refused.contains(&code) || code == "missing_scope" => {
            refusal(Some("app"), "token refused", "App-level token was refused. It needs connections:write.".to_owned(), "user")
        }
        (_, "missing_scope") => {
            let needed = if needed.is_empty() { String::new() } else { format!(" ({needed})") };
            refusal(Some("user"), "scope missing", format!("User token lacks a scope{needed}. Add it and reinstall the app."), "user")
        }
        _ if refused.contains(&code) => refusal(Some("user"), "token refused", "User token was refused. Copy it again from OAuth & Permissions.".to_owned(), "user"),
        (_, "network") => refusal(None, "can't reach Slack", "Can't reach Slack. Retrying…".to_owned(), "healing"),
        ("socket", _) => refusal(None, "connection lost", "The connection to Slack was lost. Reconnecting…".to_owned(), "healing"),
        _ => refusal(None, "error", error.to_owned(), "other"),
    }
}

// ---- The Keychain ----

/// The token kept for `account`, if any.
fn token(account: &str) -> Option<String> {
    let output = Command::new("security").args(["find-generic-password", "-s", KEYCHAIN_SERVICE, "-a", account, "-w"]).output().ok()?;
    let token = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (output.status.success() && !token.is_empty()).then_some(token)
}

/// Keeps `token` for `account`, given to `security` on its stdin so it never
/// shows in a process list.
fn keep_token(account: &str, token: &str) -> Result<(), String> {
    if token.chars().any(|c| c.is_whitespace() || c == '"' || c == '\\') {
        return Err("a token has no spaces or quotes".to_owned());
    }
    let mut child = Command::new("security").arg("-i").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let line = format!("add-generic-password -U -s \"{KEYCHAIN_SERVICE}\" -a \"{account}\" -w \"{token}\"\n");
    child.stdin.take().ok_or("no input to security")?.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if output.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&output.stderr).trim().to_owned()) }
}

/// Forgets the token kept for `account`.
fn forget_token(account: &str) {
    let _ = Command::new("security").args(["delete-generic-password", "-s", KEYCHAIN_SERVICE, "-a", account]).output();
}

/// Whether both tokens are kept, so Slack is read by Socket Mode.
pub fn configured() -> bool {
    token("app").is_some() && token("user").is_some()
}

// ---- The Web API ----

struct Api {
    agent: ureq::Agent,
}

impl Api {
    fn new() -> Result<Api, String> {
        let tls = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
        Ok(Api { agent: ureq::AgentBuilder::new().tls_connector(Arc::new(tls)).timeout(Duration::from_secs(20)).build() })
    }

    /// Calls `method` with `token` and form `params`; the answer when `ok`.
    fn call(&self, method: &str, token: &str, params: &[(&str, &str)]) -> Result<Value, String> {
        let response = self
            .agent
            .post(&format!("https://slack.com/api/{method}"))
            .set("Authorization", &format!("Bearer {token}"))
            .send_form(params)
            .map_err(|e| match e {
                ureq::Error::Status(code, _) => format!("{method}: http_{code}"),
                ureq::Error::Transport(_) => format!("{method}: network"),
            })?;
        let value: Value = response.into_json().map_err(|_| format!("{method}: network"))?;
        if value["ok"].as_bool() == Some(true) {
            return Ok(value);
        }
        let code = value["error"].as_str().unwrap_or("failed");
        Err(match value["needed"].as_str() {
            Some(needed) => format!("{method}: {code} {needed}"),
            None => format!("{method}: {code}"),
        })
    }
}

// ---- What needs the user ----

/// Who the user is, and what counts as calling them.
#[derive(Default)]
pub struct Me {
    pub id: String,
    /// The user groups the user is in, by id.
    pub groups: HashSet<String>,
    /// Threads the user posted in, by `channel:thread_ts`.
    pub threads: HashSet<String>,
    /// Channels whose `@here` and `@channel` count.
    pub follow: HashSet<String>,
}

/// Why a message needs the user, or None. A message the user wrote marks its
/// thread as theirs instead (`posted`).
pub fn why(event: &Value, me: &Me, posted: &mut Option<String>) -> Option<&'static str> {
    if event["type"] != "message" {
        return None;
    }
    let subtype = event["subtype"].as_str().unwrap_or("");
    if !["", "thread_broadcast", "file_share"].contains(&subtype) {
        return None;
    }
    let channel = event["channel"].as_str().unwrap_or("");
    let ts = event["ts"].as_str().unwrap_or("");
    let thread = event["thread_ts"].as_str();
    if event["user"].as_str() == Some(me.id.as_str()) {
        *posted = Some(format!("{channel}:{}", thread.unwrap_or(ts)));
        return None;
    }
    let text = event["text"].as_str().unwrap_or("");
    let mentioned = text.contains(&format!("<@{}>", me.id)) || me.groups.iter().any(|group| text.contains(&format!("<!subteam^{group}")));
    if event.get("bot_id").is_some_and(|bot| !bot.is_null()) && !mentioned {
        return None;
    }
    if matches!(event["channel_type"].as_str(), Some("im" | "mpim")) {
        return Some("Direct message");
    }
    if mentioned {
        return Some("Mentioned you");
    }
    if ["<!here>", "<!channel>", "<!everyone>"].iter().any(|all| text.contains(all)) && me.follow.contains(channel) {
        return Some("Followed channel");
    }
    if thread.is_some_and(|thread| thread != ts && me.threads.contains(&format!("{channel}:{thread}"))) {
        return Some("Reply in your thread");
    }
    None
}

/// Slack's markup made readable: people and channels by name, links by label.
pub fn readable(text: &str, names: &dyn Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else { break };
        let inner = &rest[start + 1..start + end];
        let (target, label) = inner.split_once('|').map_or((inner, None), |(t, l)| (t, Some(l)));
        out.push_str(&match (target.chars().next(), label) {
            (Some('@'), _) => format!("@{}", names(&target[1..])),
            (Some('#'), Some(label)) => format!("#{label}"),
            (Some('!'), _) => format!("@{}", target[1..].split('^').next().unwrap_or("")),
            (_, Some(label)) => label.to_owned(),
            _ => target.to_owned(),
        });
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn read_set(path: &Path) -> HashSet<String> {
    std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn write_set(path: &Path, set: &HashSet<String>) {
    if let Ok(text) = serde_json::to_string(set) {
        let _ = std::fs::write(path, text);
    }
}

// ---- The connection ----

/// Names fetched once and kept, people by user id and channels by id.
#[derive(Default)]
struct Names {
    people: HashMap<String, String>,
    places: HashMap<String, String>,
}

impl Names {
    fn person(&mut self, api: &Api, token: &str, id: &str) -> String {
        if let Some(name) = self.people.get(id) {
            return name.clone();
        }
        let name = api
            .call("users.info", token, &[("user", id)])
            .ok()
            .and_then(|value| {
                let user = &value["user"];
                [&user["profile"]["display_name"], &user["real_name"], &user["name"]].iter().find_map(|name| name.as_str().filter(|n| !n.is_empty()).map(str::to_owned))
            })
            .unwrap_or_else(|| id.to_owned());
        self.people.insert(id.to_owned(), name.clone());
        name
    }

    /// A channel's name without `#`; nothing for a direct message, which
    /// Aide names by who wrote it.
    fn place(&mut self, api: &Api, token: &str, channel: &str, kind: &str) -> String {
        if kind == "im" || kind == "mpim" {
            return String::new();
        }
        if let Some(name) = self.places.get(channel) {
            return name.clone();
        }
        let name = api
            .call("conversations.info", token, &[("channel", channel)])
            .ok()
            .and_then(|value| value["channel"]["name"].as_str().map(str::to_owned))
            .unwrap_or_else(|| channel.to_owned());
        self.places.insert(channel.to_owned(), name.clone());
        name
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_secs()).unwrap_or(0)
}

fn status(slack: &Slack) -> Status {
    let explained = slack.error.lock().unwrap().as_deref().map(explain);
    let since = slack.down_since.load(Ordering::SeqCst);
    Status {
        configured: configured(),
        connected: slack.connected.load(Ordering::SeqCst),
        user: slack.user.lock().unwrap().clone(),
        team: slack.team.lock().unwrap().clone(),
        reason: explained.as_ref().map(|refusal| refusal.reason.to_owned()),
        class: explained.as_ref().map(|refusal| refusal.class),
        error: explained.map(|refusal| refusal.message),
        since: (since > 0).then_some(since),
    }
}

fn set_status(app: &AppHandle, connected: bool, error: Option<String>) {
    let slack = app.state::<Slack>();
    slack.connected.store(connected, Ordering::SeqCst);
    if connected {
        slack.down_since.store(0, Ordering::SeqCst);
    } else if slack.down_since.load(Ordering::SeqCst) == 0 {
        slack.down_since.store(now(), Ordering::SeqCst);
    }
    *slack.error.lock().unwrap() = error;
    let _ = app.emit("slack-status", status(&slack));
}

/// Reads Slack for as long as this connection's generation is current,
/// reconnecting with a growing wait after a loss.
fn run(app: AppHandle, generation: u64) {
    let current = || app.state::<Slack>().generation.load(Ordering::SeqCst) == generation;
    let mut wait = Duration::from_secs(1);
    while current() {
        match connect_once(&app, &current) {
            Ok(()) => wait = Duration::from_secs(1),
            Err(error) => {
                set_status(&app, false, Some(error));
                std::thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_secs(60));
            }
        }
    }
}

/// One Socket Mode connection, until Slack or the network ends it.
fn connect_once(app: &AppHandle, current: &dyn Fn() -> bool) -> Result<(), String> {
    let (Some(app_token), Some(user_token)) = (token("app"), token("user")) else { return Err("keychain: tokens_missing".to_owned()) };
    let dir = aide::data_dir(app).ok_or("no data folder")?;
    let api = Api::new()?;
    let auth = api.call("auth.test", &user_token, &[])?;
    let mut me = Me { id: auth["user_id"].as_str().unwrap_or_default().to_owned(), ..Me::default() };
    *app.state::<Slack>().user.lock().unwrap() = auth["user"].as_str().map(str::to_owned);
    *app.state::<Slack>().team.lock().unwrap() = auth["team"].as_str().map(str::to_owned);
    if let Ok(groups) = api.call("usergroups.list", &user_token, &[("include_users", "true")]) {
        for group in groups["usergroups"].as_array().into_iter().flatten() {
            if group["users"].as_array().is_some_and(|users| users.iter().any(|user| user.as_str() == Some(me.id.as_str()))) {
                me.groups.extend(group["id"].as_str().map(str::to_owned));
            }
        }
    }
    me.threads = read_set(&dir.join(THREADS_FILE));
    me.follow = read_set(&dir.join(FOLLOW_FILE));
    let url = api.call("apps.connections.open", &app_token, &[])?["url"].as_str().ok_or("no socket url")?.to_owned();
    let (mut socket, _) = tungstenite::connect(&url).map_err(|e| format!("socket: {e}"))?;
    if let tungstenite::stream::MaybeTlsStream::NativeTls(stream) = socket.get_ref() {
        let _ = stream.get_ref().set_read_timeout(Some(Duration::from_secs(30)));
    }
    let mut names = Names::default();
    while current() {
        let message = match socket.read() {
            Ok(message) => message,
            Err(tungstenite::Error::Io(error)) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
            Err(error) => return Err(format!("socket: {error}")),
        };
        let tungstenite::Message::Text(text) = message else { continue };
        let Ok(envelope) = serde_json::from_str::<Value>(&text) else { continue };
        // Acknowledged first, within Slack's three seconds.
        if let Some(id) = envelope["envelope_id"].as_str() {
            socket.send(tungstenite::Message::Text(json!({ "envelope_id": id }).to_string())).map_err(|e| format!("socket: {e}"))?;
        }
        match envelope["type"].as_str() {
            Some("hello") => set_status(app, true, None),
            Some("disconnect") => return Ok(()),
            Some("events_api") => {
                let event = &envelope["payload"]["event"];
                let mut posted = None;
                let reason = why(event, &me, &mut posted);
                if let Some(thread) = posted
                    && me.threads.insert(thread)
                {
                    write_set(&dir.join(THREADS_FILE), &me.threads);
                }
                if let Some(reason) = reason {
                    keep(app, &api, &user_token, &mut names, event, reason);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// The longest text kept for a message.
const TEXT_LIMIT: usize = 4000;

/// Makes a message an Aide item, named and linked.
fn keep(app: &AppHandle, api: &Api, token: &str, names: &mut Names, event: &Value, reason: &str) {
    let channel = event["channel"].as_str().unwrap_or_default();
    let ts = event["ts"].as_str().unwrap_or_default();
    let kind = event["channel_type"].as_str().unwrap_or("channel");
    let author = event["user"].as_str().unwrap_or_default();
    let from = names.person(api, token, author);
    let place = names.place(api, token, channel, kind);
    let mut people = |id: &str| names.person(api, token, id);
    let cell = std::cell::RefCell::new(&mut people);
    let text: String = readable(event["text"].as_str().unwrap_or_default(), &|id| (cell.borrow_mut())(id)).chars().take(TEXT_LIMIT).collect();
    let link = api.call("chat.getPermalink", token, &[("channel", channel), ("message_ts", ts)]).ok().and_then(|value| value["permalink"].as_str().map(str::to_owned)).unwrap_or_default();
    let at = ts.parse::<f64>().map(|seconds| (seconds * 1000.0) as u64).unwrap_or_else(|_| now() * 1000);
    let item = Item { at, channel: channel.to_owned(), ts: ts.to_owned(), place, kind: kind.to_owned(), from, text, why: reason.to_owned(), link };
    aide::keep_slack(app, &item);
}

// ---- Commands ----

/// Starts reading Slack, or again from scratch after the tokens changed.
fn restart(app: &AppHandle) {
    let generation = app.state::<Slack>().generation.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || run(app, generation));
}

/// Reads Slack at start when it is set up.
pub fn start(app: &AppHandle) {
    if configured() {
        restart(app);
    }
}

/// Tries the two tokens with Slack, and only when both work keeps them and
/// connects; the answer is the user's name, to say who is connected.
#[tauri::command(async)]
pub fn slack_connect(app: AppHandle, app_token: String, user_token: String) -> Result<String, Refusal> {
    let (app_token, user_token) = (app_token.trim(), user_token.trim());
    let wrong = |field, message: &str| Refusal { field: Some(field), reason: "token refused", message: message.to_owned(), class: "user" };
    if !app_token.starts_with("xapp-") {
        return Err(wrong("app", "Starts with xapp-"));
    }
    if !user_token.starts_with("xoxp-") {
        return Err(wrong("user", "Starts with xoxp-"));
    }
    let api = Api::new().map_err(|error| explain(&error))?;
    let auth = api.call("auth.test", user_token, &[]).map_err(|error| explain(&error))?;
    api.call("apps.connections.open", app_token, &[]).map_err(|error| explain(&error))?;
    let failed = |message: String| Refusal { field: None, reason: "error", message, class: "other" };
    keep_token("app", app_token).map_err(failed)?;
    keep_token("user", user_token).map_err(failed)?;
    restart(&app);
    Ok(auth["user"].as_str().unwrap_or_default().to_owned())
}

/// Revokes the user token with Slack, forgets both tokens and stops reading
/// Slack. The Slack app stays, to connect again.
#[tauri::command(async)]
pub fn slack_disconnect(app: AppHandle) {
    let slack = app.state::<Slack>();
    slack.generation.fetch_add(1, Ordering::SeqCst);
    if let (Some(user_token), Ok(api)) = (token("user"), Api::new()) {
        let _ = api.call("auth.revoke", &user_token, &[]);
    }
    forget_token("app");
    forget_token("user");
    *slack.user.lock().unwrap() = None;
    *slack.team.lock().unwrap() = None;
    slack.connected.store(false, Ordering::SeqCst);
    slack.down_since.store(0, Ordering::SeqCst);
    *slack.error.lock().unwrap() = None;
    let _ = app.emit("slack-status", status(&slack));
}

/// Whether Slack is set up, connected, and why not.
#[tauri::command]
pub fn slack_status(slack: State<Slack>) -> Status {
    status(&slack)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me() -> Me {
        Me {
            id: "UME".into(),
            groups: ["SDEV".to_owned()].into(),
            threads: ["C1:100.0".to_owned()].into(),
            follow: ["CDEPLOY".to_owned()].into(),
        }
    }

    fn message(extra: Value) -> Value {
        let mut event = json!({ "type": "message", "channel": "C1", "channel_type": "channel", "user": "UFLORA", "ts": "200.0", "text": "hello" });
        for (key, value) in extra.as_object().unwrap() {
            event[key] = value.clone();
        }
        event
    }

    #[test]
    fn keeps_what_calls_the_user() {
        let me = me();
        let mut posted = None;
        let reason = |extra| why(&message(extra), &me, &mut None);
        assert_eq!(reason(json!({ "channel_type": "im" })), Some("Direct message"));
        assert_eq!(reason(json!({ "channel_type": "mpim" })), Some("Direct message"));
        assert_eq!(reason(json!({ "text": "ping <@UME> please" })), Some("Mentioned you"));
        assert_eq!(reason(json!({ "text": "<!subteam^SDEV|@dev> look" })), Some("Mentioned you"));
        assert_eq!(reason(json!({ "thread_ts": "100.0" })), Some("Reply in your thread"));
        assert_eq!(reason(json!({ "channel": "CDEPLOY", "text": "<!here> deploy" })), Some("Followed channel"));
        // Not: plain chatter, @here elsewhere, a bot, an edit, the user's own message.
        assert_eq!(reason(json!({})), None);
        assert_eq!(reason(json!({ "text": "<!here> lunch" })), None);
        assert_eq!(reason(json!({ "bot_id": "B1", "channel_type": "im" })), None);
        assert_eq!(reason(json!({ "subtype": "message_changed", "channel_type": "im" })), None);
        assert_eq!(why(&message(json!({ "user": "UME", "thread_ts": "300.0" })), &me, &mut posted), None);
        assert_eq!(posted.as_deref(), Some("C1:300.0"));
    }

    #[test]
    fn explains_failures_by_the_token_they_are_about() {
        let user = explain("auth.test: invalid_auth");
        assert_eq!((user.field, user.reason, user.class), (Some("user"), "token refused", "user"));
        assert_eq!(explain("apps.connections.open: not_allowed_token_type").field, Some("app"));
        let scope = explain("auth.test: missing_scope users:read");
        assert_eq!(scope.message, "User token lacks a scope (users:read). Add it and reinstall the app.");
        assert_eq!((explain("auth.test: network").reason, explain("auth.test: network").class), ("can't reach Slack", "healing"));
        assert_eq!(explain("socket: closed").class, "healing");
        assert_eq!(explain("keychain: tokens_missing").class, "user");
        assert_eq!((explain("odd").message.as_str(), explain("odd").class), ("odd", "other"));
    }

    #[test]
    fn makes_slack_markup_readable() {
        let names = |id: &str| if id == "UME" { "alice".to_owned() } else { id.to_owned() };
        assert_eq!(readable("hi <@UME>, see <#C1|dev> and <https://x.dev|the PR> &amp; <!here>", &names), "hi @alice, see #dev and the PR & @here");
        assert_eq!(readable("<https://x.dev>", &names), "https://x.dev");
    }
}
