# 0016. A daemon owns the terminals

- Status: Accepted
- Date: 2026-11-27

## Context

Every tab's program, Claude Code included, ran in a pseudo-terminal the Quas app opened, as its child, so it ended with the app, and with a page reload. Tabs came back after a restart and Claude Code resumed its conversation ([F20](../requirements.md#f20-keeping-tabs-across-restarts), [F22](../requirements.md#f22-agent-tabs-without-setup)), but a turn in progress was lost.

Quas restarts more often than it is quit: while it is developed in Quas ([D1](../development.md#d1-developing-quas-in-quas)) every saved Svelte file reloads the page and every saved Rust file restarts the app, and an update will restart it too. A user who quits it, though, expects nothing of it to keep running.

A first attempt, kept on the branch `quasd-attempt-1`, worked but grew by patches: it keyed programs by agent session, which `/clear` changes; it kept a tab's screen in two places that disagreed; it kept the app's own terminals as a fallback, doubling every path; hooks reported to the app's socket and terminal ids, which a restart replaces; and the ways the app goes away were found one by one. This decision settles those up front.

## Decision

- **One owner.** A daemon, quasd, owns every tab's pseudo-terminal and program; the app never runs one itself. quasd is the app's own executable run as `quas-app daemon <socket>`, as `quas-app hook` already is, started by the app in a session of its own when none answers. When it cannot start, a tab says so rather than falling back.
- **One per workspaces directory.** Its socket, in the user's temporary directory, is named after the protocol's major version and a hash of the workspaces directory, so a sandbox's Quas has its own and never ends another's programs. Only the user can open it.
- **Programs by tab id.** A tab has an id chosen when it opens and never changed ([F20-9](../requirements.md#f20-keeping-tabs-across-restarts)); quasd runs its program under it.
- **quasd keeps the screen.** quasd reads every program's output at all times, never letting it wait for an app, and keeps the most recent part, after what the app drew above the program when it started, such as the tab's kept screen ([F23](../requirements.md#f23-keeping-what-terminals-showed)). An app showing the program, whether it just started it or shows it again, gets what is kept that it has not drawn itself, then whatever follows, so no output falls between starting a program and showing it; a program that already ended is reported as ended. Showing it again, the app then sends its size, changed and back, so a full-screen program redraws.
- **Hooks through quasd.** A program's agent hooks report to quasd's own hook socket, naming the tab's id. quasd passes them to its apps in the order they came and keeps each agent's last report for an app that comes later.
- **Ending is explicit.** Closing a tab ends its program; a confirmed quit ends them all. Any other loss of the app leaves them running, for 5 minutes without an app; with neither programs nor an app for 10 seconds, quasd ends.
- **The protocol only grows.** Both sides say their protocol's version when they connect. Messages are JSON in length-prefixed frames; a newer side adds fields and message kinds, which an older side ignores, but never changes or removes one. A change that cannot be made so raises the major version, which names a new socket: the older quasd keeps running its programs until it has none, and the new app starts a quasd of its own.

## Alternatives considered

| Alternative | Why not |
|---|---|
| Keep terminals in the app across page reloads only | Covers saving a Svelte file, not a restart of the app. |
| Keep the app's own terminals as a fallback | Two ways of doing everything, as the first attempt found, for a daemon that is the app's own executable. |
| Run every tab inside tmux | Needs it installed, and puts another terminal between xterm.js and the program. |
| A launchd agent always running | A daemon running while Quas is not used, and an install step. |
| Keep programs running after Quit | Programs, and agents spending tokens, would run unseen. |
| Hand programs from an older quasd to a newer one | Passing pseudo-terminals between processes is possible, but not needed while the protocol only grows ([backlog](../backlog.md)). |

## Consequences

- A running quasd keeps the code it started with for as long as it has programs, however often the app is rebuilt, which is why the protocol only grows.
- A crash of quasd ends every program, as a crash of the app did before; it is kept small for that reason.
- Output older than what quasd keeps is not shown again; a program that ended is still shown by its kept screen.
- Testing it means quitting and crashing a Quas, which a test Quas beside the one in use is for ([D2](../development.md#d2-a-second-quas-for-testing)). What passes between a program and a tab can be followed in a log, and quasd can be asked what it runs, without the screen ([F43-12](../requirements.md#f43-programs-that-outlive-a-restart)).
