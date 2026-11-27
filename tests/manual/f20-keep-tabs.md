# Manual checks: F20 keeping tabs across restarts

Steps to verify the acceptance criteria of [F20](../../docs/requirements.md#f20-keeping-tabs-across-restarts). `npm test` covers what is kept and restored.

## Setup

Run the sandbox (`scripts/sandbox.sh`) with a second workspace, `login`, created with `⌘N`. Install the agent status hooks (`quas hook install`), so Claude Code tabs report their session.

## F20-1 to F20-3 Coming back

1. In `retry`, tell Claude Code `remember the word apricot`.
2. Open a terminal tab with `⌘T` `↵`, rename it `dev server` with `⌘⇧R`, and move it to the right group with `⌘⇧→`.
3. Open another terminal tab in the left group, then select `Claude Code` with `⇧⌘[`.
4. Quit Quas with `⌘Q` and start it again.
5. Ask Claude Code `which word did I ask you to remember?`

Expected:

- After step 4 `retry` shows `Claude Code` and `Terminal` in the left group, `Claude Code` active, and `dev server` in the right group. The terminals are new shells in the workspace's directory.
- In step 5 Claude Code answers `apricot`: it resumed the conversation.

## F20-4 Other workspaces

1. Give `login` a terminal tab besides its Claude Code tab, then select `retry` and quit Quas.
2. Start Quas, wait, then select `login`.

Expected: until step 2 selects `login`, its Claude Code does not run (`ps -ax | grep -c "claude"` counts only `retry`'s). Then `login` comes back with both tabs.

## F20-5 Removed workspaces

1. Remove `login` with `⌘⌫`, create a new workspace named `login` again, and select it.

Expected: it starts with a single Claude Code tab, not with the tabs the old `login` had.

## F20-6 Reload while restoring

1. In a workspace, open several tabs, rename one and move one to the right group, then select another workspace and quit.
2. Run the sandbox again, select that workspace, and reload the page with `⌘R` before every tab is open.

Expected: once the reload settles, every tab comes back with its name and group.

## F20-7 One focused cursor

1. Have a terminal tab in each group, the left one active, then quit Quas and start it again.

Expected: only the left terminal's cursor blinks; the right one shows the outlined, unfocused cursor.

## F20-8 Automatic titles stay

1. In a workspace with a repository, open a repository terminal with `⌘T`, move it right with `⇧⌘→`, then click the left group's tab and open another repository terminal there, so the left shows `<repository> 2` and the right `<repository>`.
2. Quit Quas and start it again.

Expected: the left group still shows `<repository> 2` and the right one `<repository>`.
