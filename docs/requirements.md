# Requirements

Each feature has acceptance criteria. They describe only what must hold, independent of the implementation technology, so they serve as the checklist if the app is ever rebuilt on a different stack.

## T1. Terminal in the app

### Goal

Use a shell and coding agents (Claude Code and others) inside the app window as in a real terminal. Every later feature comes down to "open a terminal in some directory", so this comes first.

### Acceptance criteria

| ID | Criterion |
|---|---|
| T1-1 | Launching the app shows a terminal filling the window, running the user's login shell (`$SHELL -l`) in the home directory. |
| T1-2 | When launched from Finder or the Dock, the shell's `PATH` matches the one in a regular terminal app. `TERM=xterm-256color` and `COLORTERM=truecolor` are set. |
| T1-3 | Running `claude` shows colors, cursor, input and screen updates the same as in a regular terminal app. |
| T1-4 | Korean IME composition is shown in place, and the shell receives the text as shown: on macOS WebKit, a syllable being composed is sent and replaced with DEL as it grows. Double-width characters such as Hangul take the correct width. |
| T1-5 | Resizing the window changes the terminal's rows and columns, and the running program redraws at the new size. |
| T1-6 | `Ctrl`, `Option` and `Esc` combinations all go to the terminal. `Cmd` combinations go to the app. As a check, `⌘K` writes a line to the app log. Key ownership follows [ADR 0002](decisions/0002-keyboard-ownership.md). |
| T1-7 | `⌘C` copies the selected text, and `⌘V` pastes the clipboard into the terminal. |
| T1-8 | Heavy output such as `yes \| head -n 1000000` does not freeze the app, and `Ctrl-C` stops it immediately. |
| T1-9 | When the shell exits, the terminal shows its exit code, and pressing `Enter` starts a new shell. |

### Out of scope

Tabs, split panes, scrollback search, keeping sessions across app restarts, theme and font settings. Later features cover these.

### Verification

This is GUI behavior, so it is not covered by CLI acceptance tests. The table above is the manual checklist. Parts that can be checked outside the GUI, such as spawning, writing to, reading from and resizing a PTY, get automated tests.

## T2. Workspaces

### Goal

Work on one task, such as a feature or a fix, across several git repositories at once. A workspace is a directory holding a worktree of each repository the task touches, all on the same branch, so an agent started in that directory sees every repository.

The behavior lives in the `quas` CLI so it can be scripted and tested without the GUI ([ADR 0003](decisions/0003-core-as-cli.md)). The directory layout, which is the only record of workspaces ([ADR 0004](decisions/0004-layout-as-state.md)), is described in [formats/workspace-layout.md](formats/workspace-layout.md).

### Acceptance criteria

| ID | Criterion |
|---|---|
| T2-1 | `quas new <name> [--branch <branch>] <repo>...` creates `<workspaces>/<name>/<repo>/` for each repository: a git worktree on `<branch>`, or on a branch named after the workspace when `--branch` is omitted. A new branch starts from the repository's default branch on `origin` after fetching it, or from `HEAD` when there is no `origin` or its default branch cannot be found. A failed fetch is an error. If the branch already exists in a repository, the worktree checks it out instead. The command prints the workspace directory. |
| T2-2 | `<workspaces>` is `$QUAS_WORKSPACES_DIR`, or `~/quas/workspaces` when it is unset or empty. |
| T2-3 | A workspace name uses lowercase letters, digits, `-`, `_` and `.`, and starts with a letter or digit. Any other name, or the name of an existing workspace, is rejected without changing anything. |
| T2-4 | A path outside a git repository, two repositories whose directories have the same name, or a branch name git does not accept, is rejected before anything is changed. |
| T2-5 | If creating any worktree fails, the worktrees and branches the command created are removed, and the workspace directory does not remain. |
| T2-6 | `quas add <name> [--branch <branch>] <repo>...` adds repositories to an existing workspace the same way, on `<branch>` or else on the branch its worktrees share (the workspace name when it has none). If they are on different branches, `--branch` is required. Agents already running in the workspace see the new repositories, because they appear inside its directory. |
| T2-7 | `quas list` prints one line per workspace with its repositories, sorted by name. `quas list --json` prints them in the JSON shape in [formats/workspace-layout.md](formats/workspace-layout.md). |
| T2-8 | `quas rm <name>` removes the workspace's worktrees and directory and keeps the branches. If any worktree has uncommitted changes, or the workspace holds entries other than its worktrees (`.DS_Store` aside), it refuses and changes nothing, unless `--force` is given. |
| T2-9 | Errors print a message on stderr and exit with status 1. Usage errors also print the usage and exit with status 2. |

### Out of scope

Choosing repositories in the GUI, opening a workspace's terminal from the GUI, PR status and pushing. Later features cover these.

### Verification

`tests/acceptance/workspaces.sh` checks the criteria against the `quas` binary, using only bash and git. Not covered automatically: the `~/quas/workspaces` default in T2-2, and running agents seeing added repositories in T2-6.
