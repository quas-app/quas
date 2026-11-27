# Manual checks: F35 terminals in a repository

Steps to verify the acceptance criteria of [F35](../../docs/requirements.md#f35-terminals-in-a-repository).

## Setup

Run a fresh sandbox, keeping its directory (`dir=$(mktemp -d); scripts/sandbox.sh "$dir"`), and select `retry`, which starts with `api-server`. Add `admin-web` and `docs-site` to it with `⇧⌘A`, so it has the three repositories.

## F35-1, F35-2 The menu

1. Press `⌘T`.
2. Press `1`, then `pwd`.
3. Press `⌘T`, `1` again.
4. Press `⌘T`, and pick Workspace with its digit; run `pwd`.

Expected: step 1 lists `admin-web`, `api-server`, `docs-site` with a dim `terminal`, a divider, `Workspace` `terminal` and `Claude Code` `agent`. Step 2 opens a tab titled `admin-web` whose shell is in `retry/admin-web`. Step 3 opens `admin-web 2`. Step 4 opens `Terminal` in `retry`.

## F35-3 The tab bar's menu

1. Right-click the tab bar right of the tabs.

Expected: New Terminal in each repository, New Workspace Terminal and New Claude Code.

## F35-4 After a restart

1. Quit Quas with `⌘Q` and run `scripts/sandbox.sh "$dir"` again.

Expected: the tabs come back titled `admin-web` and `admin-web 2`, in `retry/admin-web`.
