# Manual checks: F10 browsing for repositories

Steps to verify the acceptance criteria of [F10](../../docs/requirements.md#f10-browsing-for-repositories). The directory listing itself is covered by the unit tests of `quas-core` (`cargo test -p quas-core`).

## Setup

Use throwaway repositories in nested directories and an empty workspaces directory. Run everything in one shell, so the app sees the variable. The last line prints the repositories' directory, which the steps call `<repos>`:

```sh
export QUAS_WORKSPACES_DIR=$(mktemp -d)/workspaces
repos=$(mktemp -d)
for r in acme/api-server acme/admin-web acme/tools/cli Shared .hidden-repo deep/a/b/c/d/far vendor/node_modules/dep .cache/in-hidden; do
  git init -q -b main "$repos/$r" && git -C "$repos/$r" commit -q --allow-empty -m init
done
mkdir "$repos/empty" && touch "$repos/notes.txt"
git -C "$repos/acme/api-server" worktree add -q "$repos/acme/api-linked"
echo "$repos"
npm run tauri dev
```

```
<repos>/
  .hidden-repo/   repo   shown only after typing .
  acme/           dir
    admin-web/    repo
    api-linked/          linked worktree: not shown
    api-server/   repo
    tools/        dir
      cli/        repo
  .cache/                hidden: not looked in
  deep/           dir    a repository five levels down
  empty/                 no repository in it: not shown
  notes.txt              file: not shown
  Shared/         repo
  vendor/                only node_modules holds one: not shown
```

## F10-1 Starting point

1. Press `⌘N` and Tab.

Expected: the cursor is at the end of the path, which reads `~/`, and the list shows the directories in the home directory.

## F10-2 Listing

1. Replace the path with `<repos>/`.
2. Type `a` and delete it, type `A` and delete it, then type `.`.
3. Type `x`.
4. Replace the path with `<repos>/notes.txt/`, then with `<repos>/missing/`.

Expected:

- After step 1 the list shows `Shared`, marked as a repository, at once, and `acme/` and `deep/` as the looking finds their repositories, in the order `acme/`, `deep/`, `Shared`. `empty/`, `vendor/`, `notes.txt` and `.hidden-repo` are not listed.
- In step 2 both `a` and `A` narrow the list to `acme/`; `.` shows only `.hidden-repo`.
- After step 3 the list says nothing matches.
- In step 4 the list says why the path cannot be read instead of listing anything.

## F10-7 Only directories that lead to a repository

1. Replace the path with `<repos>/deep/`, then go down with `→` until `far` shows.
2. Replace the path with `~/`.

Expected: each step down lists one directory, then `far` as a repository. At `~/` the repositories and the directories holding one appear as they are found, while the path can be typed in; `Library/` never shows. macOS may ask once to let Quas read Desktop, Documents or Downloads.

## F10-3 Moving, completing and going up

1. Replace the path with `<repos>/`, press `→`.
2. Press `↓` three times, then `→`.
3. Press `←` twice, then `→`.
4. Press Backspace twice.
5. Click the name input, then press `↓`.

Expected:

- After step 1 the path is `<repos>/acme/` and the list is `admin-web`, `api-server`, `tools/`; `api-linked` is not listed.
- After step 2 the highlight stopped at `tools/` (the last entry), and the path is `<repos>/acme/tools/` listing `cli`.
- In step 3 `←` moves the cursor left without changing the path, and `→` moves it back right; only `→` at the end completes.
- In step 4 the first Backspace goes up to `<repos>/acme/` with `tools/` highlighted, and the second to `<repos>/` with `acme/` highlighted.
- In step 5 the highlight moves in the list although the cursor is in the name.

## F10-4 Choosing

1. Replace the path with `<repos>/acme/`, press `↵`.
2. Press `↓`, `↵`.
3. Press `↑`, `↵`.
4. Type `t`, `↵`, `↵`.
5. Click the `api-server ×` chip.
6. Type `retry` as the name, press `⌘↵`, then press `⌘⇧A`.

Expected:

- After step 1 a blue chip reads `✓ admin-web ×`, the label above reads `Repositories · 1 chosen`, `admin-web` is marked as chosen in the list, the path is still `<repos>/acme/` and the highlight is on `admin-web`.
- After step 2 chips read `✓ admin-web ×` and `✓ api-server ×`, and the label `Repositories · 2 chosen`.
- After step 3 the `admin-web` chip is gone and it is no longer marked.
- In step 4 the first `↵` opens `tools/` as `→` would, and the second chooses `cli`; the path is `<repos>/acme/tools/`.
- After step 5 only the `cli` chip is left.
- After step 6 the Add repositories dialog starts at `<repos>/acme/tools/`, with `cli` marked as already in the workspace; `↵` on it does nothing.

## F10-5 Tab

1. In the New workspace dialog, put the cursor in the path and press Tab, then Shift-Tab.

Expected: Tab moves focus to the branch and Shift-Tab back to the path, as in the other inputs; the path does not change.
