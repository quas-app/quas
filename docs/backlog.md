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
- **See more clearly where `⌃Tab` goes.** The recent tabs list ([F21](requirements.md#f21-recent-tabs-list)) shows only names, and `right` for the right group, so similar tabs are hard to tell apart and the tab reached is easy to miss. To decide what helps most: a clearer highlight, each tab's workspace, kind (agent or terminal), agent state (working ring, notifications) or what it last showed, and where the tab reached sits among the groups.

## Agent status

- **Status for `claude` typed in terminal tabs** without `quas hook install`. Agent tabs get their hooks when Quas starts them ([F22](requirements.md#f22-agent-tabs-without-setup)); a `claude` the user starts by hand still needs them installed, from the app or the CLI.
- **Follow a session reported before a restart.** A tab not opened follows another session, such as after `/clear`, only from the last report the app keeps ([F49-4](requirements.md#f49-reports-from-tabs-not-opened)); after a restart before it is opened, the tab resumes the session it had. Keep what is reported in the workspace's kept tabs ([F20](requirements.md#f20-keeping-tabs-across-restarts)) without racing the page's own keeping.

- **Restore a tab whose conversation moved to a background job.** When an agent tab's conversation is continued in a Claude Code background job, the tab's own session keeps only a `continued-in` record. After a restart Quas resumes that session as F20 says (`claude --resume <id> --settings …`), and it opens empty. Typing `/resume` there and picking the running job does not attach: Claude Code sends the empty session off as another background job (left `blocked`, named `no-conversation-content`, listed by `claude agents`) and the screen stops at `Opening "…", running in the background`. The same `/resume` works from a `claude` started fresh in another terminal and in a plain Quas terminal tab, so Quas's terminal environment is not the cause; still to tell apart is whether resuming the empty session first or the `--settings` Quas passes breaks it (try `claude --resume <id>` without `--settings`, then `/resume`). The `continued-in` record points at that stray job, not the real one, so Quas cannot tell from the transcript which job the tab was on. If it can learn that, such as from the session id its status line or hooks receive while the tab is attached, it could restart the tab with `claude attach <job id>` instead. Seen twice on 2026-11-29 with Claude Code 2.1.332.

## Resources

- **Let go of workspaces left unused.** A workspace's tabs stay in the page once opened, each with its terminal, scrollback and WebGL context (browsers allow only about sixteen of those), and keep drawing output nobody sees. When a workspace has not been looked at for a long time, such as some hours, let go of its terminals in the page while its programs run on in quasd, as a page reload does ([F43-3](requirements.md#f43-programs-that-outlive-a-restart)), and bring them back as at start when it is opened again ([F20](requirements.md#f20-keeping-tabs-across-restarts)). Reports of its agents still arrive by tab key, so notifications and the working ring do not depend on it. To decide: how long counts as unused, whether the time is a setting, whether a tab running a program in the foreground is let go of too, and whether long-idle agents or shells could also be ended in quasd, which would lose their state.

## Quality

- **License checks** for Rust and JavaScript dependencies (`cargo-deny` and a JS license checker), so every dependency stays MIT-compatible.
- **Replace the default Tauri icons** before a public release.

## Voice

- **Speak a prompt into the focused agent tab.** Push to talk with a key, then put the text in the agent's input without submitting it, so `↵` stays the user's. Recognize on the device with macOS speech recognition, or Whisper (whisper.cpp, MIT) for code words mixed into Korean, and pass the workspace's repository, branch and file names as vocabulary hints. Mark the text as a voice transcript so the agent, which knows the conversation, reads past recognition errors. Later, polish it before inserting with the conversation as context (its session is kept since [F20](requirements.md#f20-keeping-tabs-across-restarts)), through `claude -p` or the API, shown for review first. macOS dictation may already work in terminal tabs and is worth trying first.

## Later

- Hand a running program from one quasd to another, such as when quasd's protocol changes, instead of leaving the older one running beside ([F43-10](requirements.md#f43-programs-that-outlive-a-restart)).
- Agent tabs for login shells without sh syntax, such as fish: the agent runs in `$SHELL -l -i -c` with a wrapper script written for sh, zsh and bash.

- Diff view per repository.
- PR status and tracking issues per workspace.
- Split panes.
