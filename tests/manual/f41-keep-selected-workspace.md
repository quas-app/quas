# Manual checks: F41 keeping the selected workspace across restarts

Steps to verify the acceptance criteria of [F41](../../docs/requirements.md#f41-keeping-the-selected-workspace-across-restarts).

## Setup

Run the sandbox (`scripts/sandbox.sh`) with two workspaces, `retry` first and `login` second.

## F41-1, F41-2 Coming back

1. Select `login`, open a terminal tab with `⌘T`, `1`.
2. Quit Quas with `⌘Q` and start it again.
3. Select `retry`.

Expected: after step 2, `login` is selected with its two tabs. Until step 3, `retry` has started nothing: selecting it then starts its tabs, as a first selection does.

## F41-3 A removed workspace

1. Select `login`, quit Quas, and remove `login` with `quas remove login` in Terminal.app.
2. Start Quas.

Expected: `retry` is selected.
