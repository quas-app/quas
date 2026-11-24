# Manual checks: F5 creating workspaces in the app

Steps to verify the acceptance criteria of [F5](../../docs/requirements.md#f5-creating-workspaces-in-the-app) that need the app. F5-1 is covered by `tests/acceptance/repos.sh`.

## Setup

Use throwaway repositories and an empty workspaces directory. Run everything in one shell, so the app sees both variables:

```sh
export QUAS_WORKSPACES_DIR=$(mktemp -d)/workspaces
export QUAS_REPO_ROOTS=$(mktemp -d)
for r in api-server admin-web shared-schema; do
  git init -q -b main "$QUAS_REPO_ROOTS/$r" && git -C "$QUAS_REPO_ROOTS/$r" commit -q --allow-empty -m init
done
npm run tauri dev
```

## F5-5 Without workspaces

Expected: the main area reads "No workspaces yet. Press ⌘N to create one from your repositories.", and the sidebar has only "New workspace ⌘N".

## F5-2 Opening the dialog

1. Press `⌘N`.

Expected: the dialog shows the name, the branch and the repositories, with the cursor in the name. The branch's placeholder reads "same as the name", and the list shows all three repositories.

2. Type `Retry`, then replace it with `retry`.

Expected: while the name is `Retry`, the invalid name message shows under it; it disappears once the name is `retry`. With a workspace named `retry` already present, the message says it already exists instead.

## F5-3 Choosing repositories

1. With the name `retry`, press Tab twice to reach the search.
2. Type `adm`.
3. Press `↵`, type `srv`, press `↵`.
4. Type `s`, then press Backspace twice.

Expected:

- After step 2, `admin-web` is first with `adm` highlighted. `shared-schema` follows, since it also contains a, d and m in order.
- After step 3, chips read `admin-web ×` and `api-server ×`, and only `shared-schema` remains in the list.
- After step 4, the first Backspace clears `s` and the second removes the `api-server` chip.
- Clicking a chip removes it.

Then, with all three repositories in the list (remove the chips first):

5. Click a repository, then press `↑` and `↓`.
6. Press Tab several times, then Shift-Tab.

Expected:

- In step 5 the highlight moves and the cursor returns to the search; the list does not just scroll. With more repositories than fit, the list scrolls to keep the highlight visible.
- In step 6 focus cycles name, branch, repositories, name, and back with Shift-Tab, never leaving the dialog.

## F5-4 Creating and cancelling

1. With `retry` and at least one repository chosen, press `⌘↵`.
2. Run `pwd; ls; git -C admin-web branch --show-current`.
3. Press `⌘N`, type `Bad Name`, Tab, `fix/x`, Tab, `sch`, `↵`, then `⌘↵`.
4. Press `esc` and type `echo back`.

Expected:

- During step 1 the Create button reads "Creating…", a spinner says the worktrees are being created, and the sidebar still responds to the mouse. Then `retry ⌘1` is selected in the sidebar and its terminal has focus. Step 2 prints the workspace directory, the chosen repositories, and the branch `retry`.
- After step 3 the dialog stays open, the message that the name is invalid appears under the name, and the cursor is in the name. No workspace is created.
- Pressing `⌘↵` with a valid name and no repositories shows "Choose at least one repository." under the repositories and puts the cursor in the search.
- After step 4 the dialog is closed and `echo back` goes into `retry`'s terminal. The Cancel button and the × in the corner close it the same way.

## F5-5 When the selected workspace disappears

1. In another shell with the same `QUAS_WORKSPACES_DIR`, run `quas rm --force retry`.
2. Click Quas's title bar.

Expected: the sidebar has no workspaces and the main area shows the message again.
