# Requirements

Each feature has acceptance criteria. They describe only what must hold, independent of the implementation technology, so they serve as the checklist if the app is ever rebuilt on a different stack.

Features are numbered `F1`, `F2`, ... in the order they were built. `Fn-m` is acceptance criterion `m` of feature `Fn`. Tests, manual checks and commit messages refer to these IDs. Early commit messages wrote `T1` to `T3` for `F1` to `F3`.

## F1. Terminal in the app

### Goal

Use a shell and coding agents (Claude Code and others) inside the app window as in a real terminal. Every later feature comes down to "open a terminal in some directory", so this comes first.

### Acceptance criteria

| ID | Criterion |
|---|---|
| F1-1 | Launching the app shows a terminal running the user's login shell (`$SHELL -l`) in the home directory. |
| F1-2 | When launched from Finder or the Dock, the shell's `PATH` matches the one in a regular terminal app. `TERM=xterm-256color` and `COLORTERM=truecolor` are set. |
| F1-3 | Running `claude` shows colors, cursor, input and screen updates the same as in a regular terminal app. |
| F1-4 | Korean IME composition is shown in place, and the shell receives the text as shown: on macOS WebKit, a syllable being composed is sent and replaced with DEL as it grows. Double-width characters such as Hangul take the correct width. |
| F1-5 | Resizing the window changes the terminal's rows and columns, and the running program redraws at the new size. |
| F1-6 | `Ctrl`, `Option` and `Esc` combinations all go to the terminal, except `⌃Tab` and `⌃⇧Tab` since [F7](#f7-tabs). `Cmd` combinations go to the app. Key ownership follows [ADR 0002](decisions/0002-keyboard-ownership.md). |
| F1-7 | `⌘C` copies the selected text, and `⌘V` pastes the clipboard into the terminal. |
| F1-8 | Heavy output such as `yes \| head -n 1000000` does not freeze the app, and `Ctrl-C` stops it immediately. |
| F1-9 | When the shell exits, its terminal closes. (Until [F7](#f7-tabs) it showed the exit code and restarted the shell on `Enter`; with tabs, the tab closes.) |

### Out of scope

Tabs, split panes, scrollback search, keeping sessions across app restarts, theme and font settings. Later features cover these.

### Verification

This is GUI behavior, so it is not covered by CLI acceptance tests. [tests/manual/f1-terminal.md](../tests/manual/f1-terminal.md) has the steps to check each criterion by hand. Parts that can be checked outside the GUI, such as spawning, writing to, reading from and resizing a PTY, get automated tests.

## F2. Workspaces

### Goal

Work on one task, such as a feature or a fix, across several git repositories at once. A workspace is a directory holding a worktree of each repository the task touches, all on the same branch, so an agent started in that directory sees every repository.

The behavior lives in the `quas` CLI so it can be scripted and tested without the GUI ([ADR 0003](decisions/0003-core-as-cli.md)). The directory layout, which is the only record of workspaces ([ADR 0004](decisions/0004-layout-as-state.md)), is described in [formats/workspace-layout.md](formats/workspace-layout.md).

### Acceptance criteria

| ID | Criterion |
|---|---|
| F2-1 | `quas new <name> [--branch <branch>] <repo>...` creates `<workspaces>/<name>/<repo>/` for each repository: a git worktree on `<branch>`, or on a branch named after the workspace when `--branch` is omitted. A new branch starts from the repository's default branch on `origin` after fetching it, or from `HEAD` when there is no `origin` or its default branch cannot be found. A failed fetch is an error. If the branch already exists in a repository, the worktree checks it out instead. The command prints the workspace directory. |
| F2-2 | `<workspaces>` is `$QUAS_WORKSPACES_DIR`, or `~/quas/workspaces` when it is unset or empty. |
| F2-3 | A workspace name uses lowercase letters, digits, `-`, `_` and `.`, and starts with a letter or digit. Any other name, or the name of an existing workspace, is rejected without changing anything. |
| F2-4 | A path outside a git repository, two repositories whose directories have the same name, or a branch name git does not accept, is rejected before anything is changed. |
| F2-5 | If creating any worktree fails, the worktrees and branches the command created are removed, and the workspace directory does not remain. |
| F2-6 | `quas add <name> [--branch <branch>] <repo>...` adds repositories to an existing workspace the same way, on `<branch>` or else on the branch its worktrees share (the workspace name when it has none). If they are on different branches, `--branch` is required. Agents already running in the workspace see the new repositories, because they appear inside its directory. |
| F2-7 | `quas list` prints one line per workspace with its repositories, in the order the workspaces were created, oldest first, so a new one comes last. Workspaces created at the same time follow by name. `quas list --json` prints them in the JSON shape in [formats/workspace-layout.md](formats/workspace-layout.md). |
| F2-8 | `quas rm <name>` removes the workspace's worktrees and directory and keeps the branches. If any worktree has uncommitted changes, or the workspace holds entries other than its worktrees (`.DS_Store` aside), it refuses and changes nothing, unless `--force` is given. |
| F2-9 | Errors print a message on stderr and exit with status 1. Usage errors also print the usage and exit with status 2. |

### Out of scope

Choosing repositories in the GUI, opening a workspace's terminal from the GUI, PR status and pushing. Later features cover these.

### Verification

`tests/acceptance/workspaces.sh` checks the criteria against the `quas` binary, using only bash and git. Not covered automatically: the `~/quas/workspaces` default in F2-2, and running agents seeing added repositories in F2-6.

## F3. Workspaces in the app

### Goal

See the workspaces from [F2](#f2-workspaces) in the app and work in any of them with the keyboard alone. Each workspace gets its own terminal, started in the workspace directory, so an agent run there sees all of its repositories.

### Layout

```
+---------------------+---------------------------------------------------+
| Quas                | webhook-retry                                     |  <- header: selected
|                     | api-server (webhook-retry)  admin-web (webhook-   |     entry, repositories
| > webhook-retry  1  | retry)                                            |     and their branches
|   billing-export 2  +---------------------------------------------------+
|   search-reindex 3  | ~/quas/workspaces/webhook-retry % claude          |  <- terminal of the
|                     |                                                   |     selected entry
|  <- sidebar: the    |                                                   |
|  workspaces with    |                                                   |
|  their shortcuts    |                                                   |
+---------------------+---------------------------------------------------+
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| F3-1 | The window shows a sidebar and, beside it, the selected entry's header and terminal, as in the layout above. |
| F3-2 | The sidebar lists the workspaces in the order of `quas list`, so a new workspace is added at the bottom and the others keep their shortcuts. The first nine show their shortcuts. |
| F3-3 | Selecting an entry shows its terminal, started in the workspace directory on first selection. The header shows the workspace's name and each repository with its branch. |
| F3-4 | Switching entries keeps every terminal running. Returning to an entry shows its terminal as it was left. |
| F3-5 | `⌘1`–`⌘9` select the first nine workspaces, `⌘↑` and `⌘↓` the previous and next entry, stopping at the first and last. The selected terminal gets keyboard focus, also when the window becomes active. |
| F3-6 | When the window becomes active, the list is read again, so workspaces created or removed with the CLI appear or disappear. The terminal of a removed workspace is closed, and if it was selected, the first workspace is selected instead. |

### Out of scope

Creating, adding to or removing workspaces in the app, agent status, several terminals per entry. Later features cover these.

Until [F5](#f5-creating-workspaces-in-the-app), the sidebar also had a Home entry with a terminal in the home directory (`⌘0`), so the app had a terminal without workspaces. F5 removed it.

### Verification

GUI behavior, checked by hand with the steps in [tests/manual/f3-workspaces-app.md](../tests/manual/f3-workspaces-app.md). Listing reuses `quas-core`, which F2's acceptance tests cover.

## F4. Agent status

### Goal

See at a glance which workspace's agent is working, which one waits for you, and which one has finished, without switching to each terminal. Status comes from Claude Code hooks ([ADR 0006](decisions/0006-hooks-in-user-settings.md)); the names and messages involved are in [formats/agent-hooks.md](formats/agent-hooks.md).

### Layout

```
+---------------------+---------------------------------------------------+
| Quas                | webhook-retry  Needs input                        |  <- status label
|                     | api-server (webhook-retry)  admin-web (webhook-   |     beside the name
|   * webhook-retry 1 | retry)                                            |
|   * billing-export 2+---------------------------------------------------+
|   o search-reindex 3| ...                                               |
|                     |                                                   |
|                     |    * blue: working     * amber: needs input       |
|                     |    o hollow: done      (none): no agent session   |
| Agent status is off.|                                                   |
| Run quas hook       |  <- hint, only while the hooks are not installed  |
| install to turn it  |                                                   |
| on.                 |                                                   |
+---------------------+---------------------------------------------------+
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| F4-1 | `quas hook install` adds one hook for each event in [formats/agent-hooks.md](formats/agent-hooks.md) to Claude Code's user settings, `$CLAUDE_CONFIG_DIR/settings.json` or `~/.claude/settings.json`, keeping every other setting and hook. Running it again from the same binary changes nothing; from another path it replaces Quas's hooks instead of adding more. If the file is not valid JSON, it fails and leaves the file untouched. |
| F4-2 | `quas hook uninstall` removes only the hooks Quas added. `quas hook status` tells whether they are installed. |
| F4-3 | Outside a Quas terminal the installed hooks do nothing: they start no `quas` process and print nothing. |
| F4-4 | `quas hook` reads a hook event on stdin and, inside a Quas terminal, sends one message to the app's socket in the shape in [formats/agent-hooks.md](formats/agent-hooks.md). It sends nothing for input that is not a hook event, and always exits with status 0, also when the app is gone. |
| F4-5 | Every Quas terminal has `QUAS_HOOK_SOCKET` and `QUAS_TERMINAL_ID` set. Only the user can open the socket. |
| F4-6 | Each sidebar entry shows the status of the agent in its terminal, and the header shows it as a label: working after a prompt is submitted or a tool finishes, needs input on a permission request or a notification that waits for the user, done when a turn ends or a session starts. Nothing is shown when no session runs, after `SessionEnd`, or after the terminal's shell exits. With tabs, status is per tab ([F7-6](#f7-tabs)). |
| F4-7 | While the hooks are not installed, the sidebar shows a hint to run `quas hook install`. |

### Out of scope

Desktop notifications, a shortcut to jump to the next entry that needs input, agents other than Claude Code, several agents per terminal.

### Verification

`tests/acceptance/hooks.sh` checks F4-1 to F4-4 against the `quas` binary, using only bash, grep, sed and nc. [tests/manual/f4-agent-status.md](../tests/manual/f4-agent-status.md) has the steps for F4-5 to F4-7.

## F5. Creating workspaces in the app

### Goal

Start new work without leaving the app: name a workspace, pick its repositories by typing a few letters, and land in its terminal. Repositories are found automatically in the directories where they usually live.

### Layout

```
+---------------------+---------------------------------------------------+
| Quas                |   +-------------------------------------------+   |
|                     |   | New workspace                           x |   |  <- name, close
|   webhook-retry  1  |   | login-fix                                 |   |
|                     |   +-------------------------------------------+   |
| New workspace  ⌘N   |   | Branch                                    |   |  <- empty: the name
|                     |   | fix/login                                 |   |
|                     |   +-------------------------------------------+   |
|                     |   | Repositories                              |   |  <- chosen ones as
|                     |   | [api-server x] [admin-web x] sch_         |   |     chips, then the
|                     |   +-------------------------------------------+   |     search
|                     |   | > shared-schema      ~/repos/acme/shared- |   |  <- fuzzy matches,
|                     |   |   schema-docs        ~/repos/acme/schema- |   |     matched letters
|                     |   +-------------------------------------------+   |     highlighted
|                     |   | ↑↓ move  ↵ add  ⌫     [Cancel] [Create]   |   |  <- buttons show
|                     |   |                       esc      ⌘↵         |   |     their keys
|                     |   +-------------------------------------------+   |
+---------------------+---------------------------------------------------+

 without workspaces:   "No workspaces yet. Press ⌘N to create one from your repositories."
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| F5-1 | `quas repos` lists every git repository up to three directory levels below each directory in `$QUAS_REPO_ROOTS` (separated by `:`), or below `~/repos` when it is unset, sorted by name ignoring case. It does not look inside repositories, hidden directories or dependency directories such as `node_modules`, leaves out linked worktrees and anything inside the workspaces directory, and ignores missing directories. `--json` prints the shape in [formats/repositories.md](formats/repositories.md). |
| F5-2 | `⌘N` or the sidebar's "New workspace" opens a dialog with the name, the branch and the repository search, with the name focused. The branch defaults to the name. The name is checked as it is typed, against the naming rule and the existing workspaces, and a problem shows under it. |
| F5-3 | Typing in the search lists the repositories from F5-1 whose names contain the typed letters in order, best matches first, with the matched letters highlighted. `↑` and `↓` move through them, `↵` adds the highlighted one, and Backspace in an empty search removes the last one added. Added repositories show as chips that remove themselves when clicked. The arrow keys move through the list wherever focus is in the dialog, the list scrolls to keep the highlighted repository visible, and Tab cycles through the name, the branch and the search without leaving the dialog. |
| F5-4 | `⌘↵` or the Create button creates the workspace as `quas new` would, selects it and focuses its terminal. While it works, which can take seconds because each repository is fetched, the window stays responsive and the dialog shows progress and accepts no edits. If creating fails, the dialog stays open, shows the reason under the input it is about (the name, the branch or the repositories) and moves focus there. `esc`, the Cancel button or the close button closes it without creating anything and returns focus to the selected terminal, if any. |
| F5-5 | Without workspaces the window shows a message pointing to `⌘N`. When the selected workspace disappears, the first remaining one is selected, or the message is shown. |

### Out of scope

The command palette, remembering recently used repositories, configuring the search directories in the app. Adding repositories and removing workspaces in the app are in F6.

### Verification

`tests/acceptance/repos.sh` checks F5-1 against the `quas` binary, using only bash and git. [tests/manual/f5-new-workspace.md](../tests/manual/f5-new-workspace.md) has the steps for F5-2 to F5-5.

## F6. Managing workspaces in the app

### Goal

Change and finish workspaces without leaving the app: add the repositories a task turned out to need, take out the ones it no longer needs, and remove a workspace when the work is done, without losing changes by accident.

### Layout

```
 header of the selected workspace
+-------------------------------------------------------------------------+
| retry        Add repositories ⌘⇧A   Remove repositories ⌘⇧⌫   Remove    |
| api-server (retry)                                         workspace ⌘⌫ |
+-------------------------------------------------------------------------+

 ⌘⇧⌫
+-------------------------------------+
| Remove repositories from          x |
| retry                               |
+-------------------------------------+
| Their worktrees are removed. Each   |
| branch stays, the workspace keeps   |
| the rest.                           |
|                                     |
| [x] admin-web  retry  uncommitted   |
| [ ] api-server retry                |
| [x] docs-site  retry                |
|                                     |
| Uncommitted changes in admin-web    |
| will be lost. Removing discards     |
| them.                               |
+-------------------------------------+
| ↑↓ space  [Cancel] [Remove and ...] |
+-------------------------------------+

 ⌘⇧A                                        ⌘⌫
+-------------------------------------+     +-------------------------------------+
| Add repositories to               x |     | Remove workspace                  x |
| retry                               |     | retry                               |
+-------------------------------------+     +-------------------------------------+
| Repositories                        |     | Its worktrees and directory are     |
| [admin-web x] doc_                  |     | removed and its terminal is closed. |
+-------------------------------------+     | Each branch stays in its repository.|
| > docs-site     ~/repos/docs-site   |     |                                     |
|   (api-server is already in it)     |     | admin-web   retry  uncommitted ...  |
+-------------------------------------+     | api-server  retry                   |
| Branch                              |     |                                     |
| retry            <- shared branch   |     | Uncommitted changes in admin-web    |
+-------------------------------------+     | will be lost. Removing discards     |
| ↑↓ ↵ ⌫          [Cancel] [Add]      |     | them.                               |
+-------------------------------------+     +-------------------------------------+
                                            |  [Cancel] [Remove and discard ...]  |
                                            +-------------------------------------+
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| F6-1 | The header of the selected workspace has "Add repositories" (`⌘⇧A`), "Remove repositories" (`⌘⇧⌫`) and "Remove workspace" (`⌘⌫`) buttons. |
| F6-2 | `⌘⇧A` opens a dialog that picks repositories as in F5-3, without the ones already in the workspace. The branch defaults to the one the workspace's worktrees share; if they are on different branches, it must be given. Adding works as `quas add` and keeps the workspace's terminal running; the header shows the new repositories. Errors show as in F5-4. |
| F6-3 | `⌘⌫` opens a confirmation that lists the workspace's repositories with their branches and says that each branch stays. Confirming removes the workspace as `quas rm` would, closes its terminal and selects another workspace as in F5-5. |
| F6-4 | When repositories have uncommitted changes, including untracked files, the confirmation marks them, warns that the changes will be lost, and the button reads "Remove and discard changes". Changes made after the dialog opened are never discarded unseen: the first attempt finds them, the dialog shows them, and only a second confirmation discards them. |
| F6-5 | The dialogs of F5 and F6 share their keys: `esc`, the Cancel button or the close button closes without changing anything, `⌘↵` or the primary button confirms, Tab stays inside the dialog, and nothing can be edited while the action runs, which shows progress without freezing the window. |
| F6-6 | `quas rm <name> <repo>...` removes only the named repositories' worktrees from the workspace and keeps its other repositories and every branch. It refuses, changing nothing, when one of them has uncommitted changes unless `--force` is given, when a name is not one of the workspace's repositories, and when it would remove every repository. |
| F6-7 | `⌘⇧⌫` opens a dialog listing the workspace's repositories with their branches. `↑` `↓` and Space, or clicks, choose the ones to remove. Chosen repositories with uncommitted changes are warned about as in F6-4, including changes made after the dialog opened, and choosing every repository is refused with a pointer to `⌘⌫`. Confirming works as F6-6 and keeps the workspace's terminal running; the header shows the remaining repositories. |

### Out of scope

The command palette, deleting branches, recovering removed workspaces.

### Verification

Adding and removing reuse `quas-core`, which F2's acceptance tests cover. `tests/acceptance/workspaces.sh` also checks F6-6. [tests/manual/f6-manage-workspaces.md](../tests/manual/f6-manage-workspaces.md) has the steps for the app.

## F7. Tabs

### Goal

Keep several programs at hand in one workspace, such as an agent, a shell for git and a dev server, and move between them without the mouse. Moving back and forth between the two tabs in use is a single key press.

### Layout

```
+-------------------------------------------------------------------------+
| retry                Add repositories ⌘⇧A   Remove repositories ⌘⇧⌫ ... |
| api-server (retry)                                                      |
+-------------------------------------------------------------------------+
|  * Terminal x   Terminal 2 x  [Terminal 3 x]   + ⌘T                     |  <- tab bar: status dot,
+-------------------------------------------------------------------------+     title, close; the
| ~/quas/workspaces/retry %                                               |     active tab underlined
|                                                                         |
+-------------------------------------------------------------------------+

 ⌃Tab, most recently used first:      recent: [Terminal 3, Terminal 2, Terminal]
   one press, release ⌃            -> Terminal 2   recent: [Terminal 2, Terminal 3, Terminal]
   one press again, release ⌃      -> Terminal 3   (the last two alternate)
   two presses holding ⌃           -> Terminal     (further back)
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| F7-1 | Each workspace has tabs, each a terminal in the workspace directory, shown in a tab bar under the header with the active tab marked. Selecting a workspace for the first time opens one tab, an agent tab since [F8](#f8-agent-tabs). |
| F7-2 | `⌘T` opens a terminal tab and makes it active. `⌘W`, or the tab's close button, closes the active tab and ends its program, and a neighboring tab becomes active. `⌘W` never closes the window. |
| F7-3 | When a tab's program exits, the tab closes (for a failed agent, see F8-5). With no tabs left, the workspace shows a message pointing to `⌘T`. |
| F7-4 | `⌘⇧]` and `⌘⇧[` move to the next and previous tab in the bar, wrapping around. Clicking a tab activates it. |
| F7-5 | `⌃Tab` moves through the tabs in the order they were last used, most recent first, while `⌃` is held: one press goes to the previously used tab, each further press goes one further back, and releasing `⌃` makes the tab reached the most recently used. So single presses alternate between the last two tabs. `⌃⇧Tab` goes the other way. Neither key reaches the terminal. |
| F7-6 | Agent status is kept per tab and shown in its tab. The sidebar and header show the most urgent status among a workspace's tabs: needs input, then working, then done. |
| F7-7 | Shortcuts match physical keys, so they work with any input source, including Korean. |

### Out of scope

Renaming or reordering tabs, split panes, keeping tabs across app restarts, choosing what a workspace starts with (see the [backlog](backlog.md)).

### Verification

GUI behavior, checked by hand with the steps in [tests/manual/f7-tabs.md](../tests/manual/f7-tabs.md).

## F8. Agent tabs

### Goal

Open a workspace and land in a coding agent, without typing its command. Claude Code is the only built-in agent for now; the design takes in Codex and others later ([ADR 0007](decisions/0007-agents-as-data.md)).

### Layout

```
+-------------------------------------------------------------------------+
| [Claude Code x]  Terminal x   + Terminal ⌘T   + Claude Code ⌘⇧T          |  <- one button per
+-------------------------------------------------------------------------+     built-in agent
| ╭ Claude Code ──────────────────────────────────╮                       |
| │ > _                                            │                       |
| ╰────────────────────────────────────────────────╯                       |
+-------------------------------------------------------------------------+

 the agent fails, for example when the folder is not trusted:
| Claude Code didn't start because this folder isn't trusted.             |
| [Claude Code exited with code 1. Press Enter to close.]                 |
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| F8-1 | Quas knows its built-in agents as data, each with an id, a name, its command and whether it reports status. For now the only one is Claude Code (`claude`). |
| F8-2 | A workspace's first tab runs the first built-in agent, Claude Code, in the workspace directory, and is titled after it. |
| F8-3 | `⌘⇧T` opens another tab with the first agent. The tab bar has a button for a terminal and one for each built-in agent. A tab is titled after its agent, or "Terminal"; when an open tab already has that title, it gets the smallest number no open tab uses, such as "Claude Code 2", so closed tabs free their numbers. |
| F8-4 | An agent runs in the user's login shell, so it finds the same programs and environment as in a regular terminal, and its tab gets the hook environment of F4-5. |
| F8-5 | When the agent exits cleanly, such as with `/exit`, its tab closes. When it fails, the tab shows the agent's name and exit code and closes on Enter. |
| F8-6 | A tab that opens in a workspace without tabs gets keyboard focus right away. |

### Out of scope

Choosing what a workspace starts with, agents added in settings, status for agents other than Claude Code. See the [backlog](backlog.md).

### Verification

`quas-core` unit tests check the agent list and the script that runs an agent. [tests/manual/f8-agent-tabs.md](../tests/manual/f8-agent-tabs.md) has the steps for the app.

## F9. Input source per tab

### Goal

Type in each tab in its own language without switching input sources by hand: for example Korean to an agent and English in a shell.

### Behavior

macOS shares one input source across apps (or keeps one per window when set to), and the app is a single window, so the app switches the source itself when the shown tab changes:

```
  tab shown         input source         what the app does
  ------------      ------------------   ----------------------------------------------
  Claude Code       ABC                  first shown: selects English
  ⌘T  Terminal      ABC                  first shown: selects English
  user picks 2-Set  2-Set Korean
  ⌃Tab Claude Code  ABC                  remembers 2-Set for Terminal, selects ABC
  ⌃Tab Terminal     2-Set Korean         remembers ABC for Claude Code, selects 2-Set
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| F9-1 | When the shown tab changes, by any of the ways in F3, F7 and F8, the input source in use is remembered for the tab left, and the source remembered for the tab shown is selected. |
| F9-2 | A tab shown for the first time starts in English: the ASCII-capable input source macOS reports, such as ABC or U.S., and remembers it. |
| F9-3 | Typing in a tab follows its source, including Korean composition as in F1-4. |
| F9-4 | Another app changing the input source does not change what a tab remembers: when the window is left, the shown tab remembers the source in use, and when the window becomes active again, that source is selected. Memory lasts while the app runs; a closed tab forgets its source. |

### Out of scope

Remembering sources across app restarts, a default source per agent.

### Verification

[tests/manual/f9-input-source.md](../tests/manual/f9-input-source.md) has the steps.
