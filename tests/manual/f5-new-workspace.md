# Manual checks: F5 creating workspaces in the app

Steps to verify the acceptance criteria of [F5](../../docs/requirements.md#f5-creating-workspaces-in-the-app) that need the app. [F10](../../docs/requirements.md#f10-browsing-for-repositories) replaced F5-1 and F5-3; [f10-browse-repositories.md](f10-browse-repositories.md) covers choosing repositories.

## Setup

Use throwaway repositories and an empty workspaces directory. Run everything in one shell, so the app sees the variable. The last line prints the repositories' directory, which the steps call `<repos>`:

```sh
export QUAS_WORKSPACES_DIR=$(mktemp -d)/workspaces
repos=$(mktemp -d)
for r in api-server admin-web shared-schema; do
  git init -q -b main "$repos/$r" && git -C "$repos/$r" commit -q --allow-empty -m init
done
echo "$repos"
npm run tauri dev
```

## F5-5 Without workspaces

Expected: the main area reads "No workspaces yet. Press ⌘N to create one from your repositories.", and the sidebar has only "New workspace ⌘N".

## F5-2 Opening the dialog

1. Press `⌘N`.

Expected: the dialog shows the name, the repositories and the branch, with the cursor in the name. The branch's placeholder reads "same as the name", and the path reads `~/`.

2. Type `Retry`, then replace it with `retry`.

Expected: while the name is `Retry`, the invalid name message shows under it; it disappears once the name is `retry`. With a workspace named `retry` already present, the message says it already exists instead.

## F5-4 Creating and cancelling

1. With the name `retry`, press Tab, replace the path with `<repos>/`, press `↵` to choose `admin-web`, then press `⌘↵`.
2. Run `pwd; ls; git -C admin-web branch --show-current`.
3. Press `⌘N`, type `Bad Name`, Tab, replace the path with `<repos>/sh`, press `↵`, Tab, type `fix/x`, then `⌘↵`.
4. Press `esc` and type `echo back`.

Expected:

- During step 1 the Create button reads "Creating…", a spinner says the worktrees are being created, and the sidebar still responds to the mouse. Then `retry ⌘1` is selected in the sidebar and its terminal has focus. Step 2 prints the workspace directory, `admin-web`, and the branch `retry`.
- After step 3 the dialog stays open, the message that the name is invalid appears under the name, and the cursor is in the name. No workspace is created.
- Pressing `⌘↵` with a valid name and no repositories shows "Choose at least one repository." under the repositories and puts the cursor in the path.
- After step 4 the dialog is closed and `echo back` goes into `retry`'s terminal. The Cancel button and the × in the corner close it the same way.

## F5-5 When the selected workspace disappears

1. In another shell with the same `QUAS_WORKSPACES_DIR`, run `quas rm --force retry`.
2. Click Quas's title bar.

Expected: the sidebar has no workspaces and the main area shows the message again.
