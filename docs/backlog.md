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
- **Show the recent tabs while ⌃Tab is held.** A quick ⌃Tab keeps going straight to the previous tab. Holding ⌃ a moment longer, or pressing Tab a second time while ⌃ is held, pops up the recent tabs in their order at once, with the one each further ⌃Tab reaches highlighted, as ⌘Tab between apps on macOS or Alt+Tab on Windows do; releasing ⌃ goes there. How ⌃Tab moves stays as it is ([F7](requirements.md#f7-tabs)); only the list is new.

## Agent status

- **Desktop notifications** when an agent needs input.
- **Install the hooks from the app**, instead of pointing to `quas hook install`.

## Quality

- **License checks** for Rust and JavaScript dependencies (`cargo-deny` and a JS license checker), so every dependency stays MIT-compatible.
- **Replace the default Tauri icons** before a public release.

## Voice

- **Speak a prompt into the focused agent tab.** Push to talk with a key, then put the text in the agent's input without submitting it, so `↵` stays the user's. Recognize on the device with macOS speech recognition, or Whisper (whisper.cpp, MIT) for code words mixed into Korean, and pass the workspace's repository, branch and file names as vocabulary hints. Mark the text as a voice transcript so the agent, which knows the conversation, reads past recognition errors. Later, polish it before inserting with the conversation as context (its session is kept since [F20](requirements.md#f20-keeping-tabs-across-restarts)), through `claude -p` or the API, shown for review first. macOS dictation may already work in terminal tabs and is worth trying first.

## Keeping tabs

- **Restore what terminal tabs showed.** Keep their scrollback, with xterm's serialize addon, in a file in the app's data directory rather than the webview's storage, and mark where it ends. Decide how to treat secrets printed in a terminal. Agent tabs redraw their own screen and resume their conversation ([F20](requirements.md#f20-keeping-tabs-across-restarts)).
- **Offer the command a terminal tab was running.** Read the foreground command when quitting and type it into the new shell without running it, so `↵` starts it again; running it unasked could repeat a push or a migration.

## Later

- Agent tabs for login shells without sh syntax, such as fish: the agent runs in `$SHELL -l -i -c` with a wrapper script written for sh, zsh and bash.

- Diff view per repository.
- PR status and tracking issues per workspace.
- Keeping tabs and their programs across app restarts.
- Split panes.
