# Backlog

Work that has been asked for or deferred, roughly in the order it may be picked up. Each item becomes a feature in [requirements](requirements.md) when it is built.

## Dropping files

- **Drag images into a Claude Code tab.** Dropping image files, such as screenshots, on an agent tab types their paths into its input, quoted and separated by spaces, without submitting, as macOS terminals do; Claude Code attaches an image given by its path. Tauri's drag and drop event gives the paths, and the tab under the pointer gets them. Decide whether any file, and terminal tabs, get the same, and what shows while dragging over a tab. Check that pasting an image with `⌃V` reaches Claude Code too.

## Tab groups

- **Reorder tabs within a group.** Tabs stay in the order they were opened ([F7](requirements.md#f7-tabs)), and moving between groups puts a tab where the groups meet ([F17](requirements.md#f17-tab-groups)). Move the active tab one place left or right within its group with keys, such as `⌃⇧⌘←` `⌃⇧⌘→` (to be checked against the keys taken), and by dragging a tab in the tab bar; dragging onto the other group could move it there at that place. Show the keys in the key bar ([F19](requirements.md#f19-key-bar)) and the tab's context menu ([F29](requirements.md#f29-context-menus)), and keep the order across restarts, as [F20](requirements.md#f20-keeping-tabs-across-restarts) keeps it already.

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
- **Status for `claude` typed in terminal tabs** without `quas hook install`. Agent tabs get their hooks when Quas starts them ([F22](requirements.md#f22-agent-tabs-without-setup)); a `claude` the user starts by hand still needs them installed, from the app or the CLI.

## Quality

- **License checks** for Rust and JavaScript dependencies (`cargo-deny` and a JS license checker), so every dependency stays MIT-compatible.
- **Replace the default Tauri icons** before a public release.

## Voice

- **Speak a prompt into the focused agent tab.** Push to talk with a key, then put the text in the agent's input without submitting it, so `↵` stays the user's. Recognize on the device with macOS speech recognition, or Whisper (whisper.cpp, MIT) for code words mixed into Korean, and pass the workspace's repository, branch and file names as vocabulary hints. Mark the text as a voice transcript so the agent, which knows the conversation, reads past recognition errors. Later, polish it before inserting with the conversation as context (its session is kept since [F20](requirements.md#f20-keeping-tabs-across-restarts)), through `claude -p` or the API, shown for review first. macOS dictation may already work in terminal tabs and is worth trying first.

## Later

- Agent tabs for login shells without sh syntax, such as fish: the agent runs in `$SHELL -l -i -c` with a wrapper script written for sh, zsh and bash.

- Diff view per repository.
- PR status and tracking issues per workspace.
- Split panes.
