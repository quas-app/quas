# 0010. Agent tabs get their hooks when Quas starts them

- Status: Accepted
- Date: 2026-11-26

## Context

[ADR 0006](0006-hooks-in-user-settings.md) put Quas's status hooks in the user's Claude Code settings, because users started `claude` themselves in a terminal, where Quas cannot add arguments. Since then agent tabs ([F8](../requirements.md#f8-agent-tabs)) start the agent themselves. Without `quas hook install` they showed no status, and no session id ever arrived, so every restart began new conversations instead of resuming them ([F20](../requirements.md#f20-keeping-tabs-across-restarts)).

Claude Code takes more settings for one run with `--settings <file-or-json>`, and hooks given there run as installed ones do. It takes a session id to use with `--session-id <uuid>`. Resuming a session in which no prompt was sent fails with "No conversation found". Both were tried with Claude Code 2.1.332.

## Decision

- An agent tab passes Quas's hooks with the command: `claude --settings '{"hooks": ...}'`, the same hooks `quas hook install` writes ([formats/agent-hooks.md](../formats/agent-hooks.md)). When they are installed in the user's settings, none are passed, so no event arrives twice.
- The hooks run the app's own executable, `quas-app hook`, which forwards the event as `quas hook` does. The app has no separate `quas` binary to find, so it does not look for one.
- Quas chooses each Claude Code tab's session id and starts it with `--session-id`. A tab coming back after a restart resumes it with `--resume` when the session has a conversation, and starts it again with `--session-id` when it has none. A session has a conversation when Claude Code has written its transcript, `<id>.jsonl` in a directory under `projects` in its configuration directory (`$CLAUDE_CONFIG_DIR`, or `~/.claude`).
- The hooks still report the session, and a reported one replaces the chosen one, so a new session after `/clear` is followed.

```
 Quas                                           claude (agent tab)
 +-------------------------------------+        +------------------------------+
 | session id: chosen, or kept (F20)   |        | --session-id <id>  (none yet)|
 | ~/.claude/projects/*/<id>.jsonl ?  -+------> | --resume <id>      (exists)  |
 | hooks installed by the user?       -+------> | --settings '{"hooks": ...}'  |
 +-------------------------------------+        |    'quas-app' hook  ---------+--> app socket
                                                +------------------------------+
```

## Alternatives considered

| Alternative | Why not |
|---|---|
| Keep requiring `quas hook install` | The reason agent tabs showed nothing and lost conversations. It also edits a file Quas does not own. |
| Install the hooks from the app with a button | Still a step to take, still edits the user's settings, and does nothing for sessions. |
| Resume with `--continue` | Picks the latest conversation in the directory, the same one for every Claude Code tab of a workspace. |
| Try `--resume` and start anew if it fails | The failure is only a message and an exit; telling it apart from the user quitting needs guessing. |

## Consequences

- Agent tabs show status and resume conversations with no setup, and Claude Code outside Quas is untouched.
- Whether a session has a conversation is read from where Claude Code keeps transcripts, which it does not document. If that changes, a tab whose session is not found starts it anew with the same id, which fails if a conversation does exist; the check is one function to update.
- Claude Code's configuration directory is read from the app's environment. A `CLAUDE_CONFIG_DIR` set only in the user's shell startup files is not seen by a Quas started from Finder, so transcripts and installed hooks are then looked for in `~/.claude`.
- `claude` typed in a terminal tab still reports only with the hooks installed ([backlog](../backlog.md)).
- Each hook event starts the app's executable for a moment, as it started `quas` before. It exits before the app would start.
