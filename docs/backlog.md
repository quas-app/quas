# Backlog

Work that has been asked for or deferred, roughly in the order it may be picked up. Each item becomes a feature in [requirements](requirements.md) when it is built.

## Starting workspaces

- **Choose what a workspace starts with.** Workspaces start with a Claude Code tab ([F8](requirements.md#f8-agent-tabs)). Later, choose per workspace or as an app default between a terminal, Claude Code, Codex and other agents, and decide where that choice is stored ([ADR 0004](decisions/0004-layout-as-state.md) keeps no state today).
- **Agents beyond the built-in ones.** Let users add agents with a name and a command in a settings file ([ADR 0007](decisions/0007-agents-as-data.md)).
- **Codex as a built-in agent**, one more entry in `agents.rs`.
- **Status for Codex and other agents**, through whatever notification mechanism each offers.

## Keyboard

- **Command palette (`⌘K`).** Find and run every action by name: new workspace, add or remove repositories, remove the workspace, go to a workspace or tab.
- **Jump to the next workspace that needs input.**

## Agent status

- **Desktop notifications** when an agent needs input.
- **Install the hooks from the app**, instead of pointing to `quas hook install`.

## Appearance

- **No gap before the new tab button in an empty tab bar.** With every tab of a workspace closed, the divider and margin that set the `+ ⌘T` button apart from the tabs ([F16](requirements.md#f16-choosing-a-new-tab-from-a-menu)) still show, leaving empty space on its left.

## Quality

- **License checks** for Rust and JavaScript dependencies (`cargo-deny` and a JS license checker), so every dependency stays MIT-compatible.
- **Unit tests for front-end logic** such as path completion and shortcut matching.
- **Replace the default Tauri icons** before a public release.

## Later

- Agent tabs for login shells without sh syntax, such as fish: the agent runs in `$SHELL -l -i -c` with a wrapper script written for sh, zsh and bash.

- Diff view per repository.
- PR status and tracking issues per workspace.
- Keeping tabs and their programs across app restarts.
- Split panes.
