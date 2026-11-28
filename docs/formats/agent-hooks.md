# Agent hooks

How agent status gets from Claude Code to the app ([ADR 0006](../decisions/0006-hooks-in-user-settings.md), [ADR 0010](../decisions/0010-hooks-passed-at-launch.md)). Any implementation must keep these names and shapes.

```
 Quas terminal (PTY)                          app
 +------------------------------+             +-----------------------------+
 | env QUAS_HOOK_SOCKET, ...ID  |             | listens on QUAS_HOOK_SOCKET |
 |                              |             |                             |
 |  claude                      |             |  message -> status          |
 |    hook event                |  JSON line  |  -> sidebar of the entry    |
 |    -> quas hook  ------------+-----------> |     that owns the terminal  |
 +------------------------------+             +-----------------------------+
```

## Terminal environment

Every Quas terminal sets:

| Variable | Value |
|---|---|
| `QUAS_HOOK_SOCKET` | Path of the Unix socket the app listens on. Only the user can open it. |
| `QUAS_TERMINAL_ID` | Id of the terminal, unique while the app runs. |

## Installed hooks

`quas hook install` adds one matcher group per event to `hooks` in Claude Code's user settings:

```json
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "[ -n \"$QUAS_HOOK_SOCKET\" ] && '/path/to/quas' hook || true # quas-hook",
            "async": true
          }
        ]
      }
    ]
  }
}
```

- Events: `SessionStart`, `UserPromptSubmit`, `PostToolUse`, `PermissionRequest`, `Notification`, `Stop`, `StopFailure`, `SessionEnd`.
- `Notification` has the matcher `permission_prompt|elicitation_dialog|agent_needs_input`, so only notifications that wait for the user arrive. `idle_prompt` is left out: Claude Code sends it when a finished turn has sat idle for a while, and a done session should stay done.
- The path to `quas` is single-quoted for the shell, with each `'` in it written as `'\''`.
- The command ends with `# quas-hook`. That suffix is how Quas recognizes its own entries when it installs again or uninstalls.

## Hooks passed to agent tabs

An agent tab started by the app gets the same `hooks` object with the command (`claude --settings '<JSON>'`), unless they are installed in the user's settings. Its command runs the app's executable instead of `quas`: `'/path/to/quas-app' hook`, which behaves as `quas hook` below.

## Socket messages

`quas hook`, or `quas-app hook`, reads the hook's JSON from stdin and sends one line to the socket:

```json
{"terminal":"4","event":"Stop","session":"8f2c...","detail":"Tests pass; the fix is in place.","text":"Tests pass; the fix is in place.\n\nThe failing case was ..."}
```

| Field | Meaning |
|---|---|
| `terminal` | `QUAS_TERMINAL_ID` of the terminal the agent runs in |
| `event` | `hook_event_name` from the hook input |
| `session` | `session_id` from the hook input, omitted when absent |
| `detail` | What the event is about, in one line, for notifications (F47-9), omitted when there is none: `last_assistant_message` for `Stop` and `StopFailure`, `message` for `Notification`, and for `PermissionRequest` `tool_name` with what `tool_input` acts on (`command`, `file_path`, `url`, `pattern`, `description`, `query` or `prompt`, the first there), as `Bash: npm test`. It is the first line that is not empty, cut to 120 characters with `…`. |
| `text` | The same, whole, for the notification's popup (F47-12), omitted when there is none: for `PermissionRequest` `tool_name` and, on the lines after it, what `tool_input` acts on, or else `tool_input` as JSON. Cut to 4,000 characters with `…`. |

It sends nothing when either variable is unset or stdin is not a hook event, gives up after one second, and always exits with status 0.

## Status

The app turns each message into the status of the terminal's entry:

| Events | Status | Shown as |
|---|---|---|
| `UserPromptSubmit`, `PostToolUse` | working | blue dot, "Working" |
| `PermissionRequest`, `Notification` | needs input | amber dot, "Needs input" |
| `SessionStart`, `Stop`, `StopFailure` | done | hollow dot, "Done" |
| `SessionEnd`, or the terminal's shell exits | none | no dot |

Since [F25](../requirements.md#f25-no-agent-status-shown) the app shows none of these; it still tracks the status.
