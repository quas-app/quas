# Manual checks: F41 keeping the selected workspace across restarts

Steps to verify the acceptance criteria of [F41](../../docs/requirements.md#f41-keeping-the-selected-workspace-across-restarts).

## Setup

Run the sandbox (`scripts/sandbox.sh`), which has `retry`, and create a second workspace, `login`, with `⌘N`. Each starts with a Claude Code tab when first selected.

## F41-1, F41-2 Coming back

1. Select `login`, open a terminal tab with `⌘T`, `1`.
2. Quit Quas with `⌘Q` and start it again.
3. Select `retry`.

Expected: after step 2, `login` is selected with its two tabs, and `pgrep -fl -- '--session-id|--resume'` in another shell lists one `claude`, `login`'s: `retry` has started nothing. After step 3 it lists two, as selecting `retry` starts its tabs, as a first selection does.

## F41-3 A removed workspace

1. Select `login` and quit Quas. In another shell with the sandbox's `QUAS_WORKSPACES_DIR` (as `scripts/sandbox.sh` prints it), run `target/debug/quas rm --force login`.
2. Start Quas.

Expected: `retry` is selected.
