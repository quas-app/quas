# 0006. Agent status hooks live in the user's Claude Code settings

- Status: Accepted; for agent tabs, superseded by [0010](0010-hooks-passed-at-launch.md)
- Date: 2026-11-24

## Context

The app shows whether the agent in each terminal is working, waiting for the user, or done ([F4](../requirements.md#f4-agent-status)). Claude Code reports this through hooks. Users start `claude` themselves, by typing it in a Quas terminal, often in a subdirectory or a worktree, sometimes through an alias.

Claude Code's documentation offers no environment variable that adds hooks to a session. Hooks do inherit the environment of the shell that started `claude`.

## Decision

`quas hook install` adds one command hook per event to the user's Claude Code settings (`$CLAUDE_CONFIG_DIR/settings.json`, or `~/.claude/settings.json`). The command only acts when [`QUAS_HOOK_SOCKET`](../formats/agent-hooks.md) is set, which only Quas terminals do, so `claude` used anywhere else behaves as before. Installing is an explicit command the user runs; the app only suggests it.

```
  ~/.claude/settings.json                     a Quas terminal
  +-----------------------------------+      QUAS_HOOK_SOCKET=/tmp/quas-123.sock
  | hooks:                            |      QUAS_TERMINAL_ID=4
  |   Stop:                           |        |
  |     [ -n "$QUAS_HOOK_SOCKET" ] && |        | claude
  |       quas hook || true           |        v
  |       # quas-hook                 |      hook runs `quas hook`  --JSON line-->  app socket
  +-----------------------------------+
                                             elsewhere: QUAS_HOOK_SOCKET unset, the hook does nothing
```

## Alternatives considered

| Alternative | Why not |
|---|---|
| Put a `claude` wrapper first on the terminal's `PATH` that adds `--settings` | Fragile. Login shells often prepend `~/.local/bin`, where `claude` is installed, which puts the real `claude` first again. Aliases bypass it too. |
| Write `.claude/settings.local.json` into each workspace directory | Only applies when `claude` starts in the workspace directory itself. Whether it applies in a repository below it is not documented. |
| Ask users to start `claude --settings <file>` | Easy to forget, and the point is to work with a plain `claude`. |

## Consequences

- Quas edits a file it does not own. It touches only entries whose command ends with `# quas-hook`, keeps everything else as it was, refuses invalid JSON, and writes through a temporary file. `quas hook uninstall` removes its entries again.
- The hook command holds the absolute path of the `quas` binary that installed it. If that binary moves, the hook fails silently (it runs asynchronously and ends with `|| true`), and the user runs `quas hook install` again.
- Inside Quas terminals each event starts one short `quas` process. The hooks are asynchronous, so the agent never waits for them.
