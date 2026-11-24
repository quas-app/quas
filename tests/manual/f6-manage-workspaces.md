# Manual checks: F6 managing workspaces in the app

Steps to verify the acceptance criteria of [F6](../../docs/requirements.md#f6-managing-workspaces-in-the-app).

## Setup

Use throwaway repositories and a workspace with one of them. Run everything in one shell, so the app sees both variables:

```sh
export QUAS_WORKSPACES_DIR=$(mktemp -d)/workspaces
export QUAS_REPO_ROOTS=$(mktemp -d)
for r in api-server admin-web docs-site; do
  git init -q -b main "$QUAS_REPO_ROOTS/$r" && git -C "$QUAS_REPO_ROOTS/$r" commit -q --allow-empty -m init
done
cargo build -p quas-cli
target/debug/quas new retry "$QUAS_REPO_ROOTS/api-server"
npm run tauri dev
```

## F6-1 Header buttons

Expected: the header of `retry` shows "Add repositories ⌘⇧A", "Remove repositories ⌘⇧⌫" and "Remove workspace ⌘⌫" on the right.

## F6-2 Adding repositories

1. Press `⌘⇧A`.
2. Type `adm`, `↵`, `doc`, `↵`, then `⌘↵`.

Expected:

- The dialog lists `admin-web` and `docs-site` but not `api-server`, and the branch placeholder reads `retry`.
- After `⌘↵` the header shows `admin-web (retry)`, `api-server (retry)` and `docs-site (retry)`, and the terminal still shows what it showed before and has focus.

## F6-7 Removing repositories

1. In the terminal, run `echo x > admin-web/new.txt`.
2. Press `⌘⇧⌫`. Press Space, `↓`, `↓`, Space to choose `admin-web` and `docs-site`.
3. Press `↑`, Space to choose `api-server` as well, then `⌘↵`.
4. Press Space to unchoose `api-server`, then `⌘↵`.
5. In another shell, run `git -C "$QUAS_REPO_ROOTS/admin-web" branch --list retry`.

Expected:

- After step 2, `admin-web` is marked "uncommitted changes", the warning names only `admin-web`, and the button reads "Remove and discard changes".
- After step 3 nothing is removed, and the dialog says that would leave the workspace without repositories and points to `⌘⌫`.
- After step 4 the header shows only `api-server (retry)`, and the terminal keeps running with focus.
- Step 5 prints `retry`: the branch stays.

Add `admin-web` and `docs-site` back with `⌘⇧A` for the next checks.

## F6-4 Removing with changes known when opening

1. In the terminal, run `echo x > admin-web/new.txt`.
2. Press `⌘⌫`.
3. Press `esc`.

Expected: the dialog marks `admin-web` with "uncommitted changes", warns that they will be lost, and the button reads "Remove and discard changes". `esc` closes it and `retry` is still there.

## F6-4 Removing with changes made after opening

1. Run `rm admin-web/new.txt`, then press `⌘⌫`. The dialog shows no warning and the button reads "Remove".
2. From another shell, run `echo y > "$QUAS_WORKSPACES_DIR/retry/docs-site/late.txt"`.
3. Press `⌘↵`.

Expected: `retry` is not removed. The dialog now marks `docs-site`, shows the warning, and the button reads "Remove and discard changes".

4. From the other shell, run `echo z > "$QUAS_WORKSPACES_DIR/retry/admin-web/later.txt"`.
5. Press `⌘↵`.

Expected: `retry` is still not removed, because `admin-web`'s changes were not shown. The dialog now marks both `admin-web` and `docs-site`.

## F6-3 Removing

1. Press `⌘↵` again.
2. In the other shell, run `git -C "$QUAS_REPO_ROOTS/docs-site" branch --list retry` and `git -C "$QUAS_REPO_ROOTS/docs-site" worktree list`.

Expected: the sidebar has no workspaces and the main area shows the "No workspaces yet" message. The branch `retry` still exists, and the worktree list shows only the repository itself.

## F6-5 Shared dialog keys

In each of the four dialogs (`⌘N`, `⌘⇧A`, `⌘⇧⌫`, `⌘⌫`):

Expected: `esc`, the Cancel button and the × close it without changes; Tab cycles through its inputs only; while an action runs, the primary button shows progress (for example "Removing…"), inputs cannot be edited, and the sidebar still responds to the mouse.
