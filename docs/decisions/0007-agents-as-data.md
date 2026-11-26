# 0007. Agents are data, run inside the login shell

- Status: Accepted
- Date: 2026-11-24

## Context

Workspaces start with a coding agent ([F8](../requirements.md#f8-agent-tabs)). Claude Code is the only one built in for now, but Codex and other agents may follow, and each differs only in the command that starts it and in whether it can report its status ([ADR 0006](0006-hooks-in-user-settings.md)).

## Decision

- An agent is a record: an id, a name, the command that starts it, and whether it reports status. The built-in agents are a list in `quas-core` (`agents.rs`); the app reads it and offers each one. Code that opens tabs never names a particular agent.
- An agent runs as the command of the user's login shell, `$SHELL -l -i -c '<agent>'`, so it finds the same programs, aliases and environment as in a regular terminal, and the tab's terminal ends when the agent ends.
- When the agent exits cleanly, its tab closes. When it fails, for example because it is not installed, the tab shows the exit code and closes on Enter, so the reason can be read.

```
  quas-core agents.rs                 app                      tab
  +----------------------------+     +------------------+     +--------------------------------+
  | claude  "Claude Code"      | --> | + Claude Code ⌘⇧T| --> | $SHELL -l -i -c 'claude; ...'  |
  |   claude, reports status   |     | (one button per  |     |   exits 0  -> tab closes       |
  | (more entries later,       |     |  entry)          |     |   fails    -> code shown,      |
  |  such as codex)            |     | first tab: 1st   |     |               Enter closes     |
  +----------------------------+     +------------------+     +--------------------------------+
```

Since [F16](../requirements.md#f16-choosing-a-new-tab-from-a-menu), one `⌘T` menu lists the agents instead of a button per agent.

## Consequences

- Adding a built-in agent is one entry in the list. Letting users add their own is a matter of reading more entries from a settings file ([backlog](../backlog.md)).
- Status reporting stays per agent: Claude Code reports through hooks, others show no status until they get an adapter.
- An agent can also say how it resumes a session, such as Claude Code's `--resume`, so a kept tab continues its conversation after a restart ([F20](../requirements.md#f20-keeping-tabs-across-restarts)); an agent without one starts anew. It can say how to start a session with a chosen id (`--session-id`), how to tell whether a session has a conversation, and how to pass hooks for one run (`--settings`), so its tabs work without setup ([F22](../requirements.md#f22-agent-tabs-without-setup), [ADR 0010](0010-hooks-passed-at-launch.md)).
- Because the agent is the shell's command, there is no shell to return to after it exits; a terminal tab (`⌘T`) serves that.
