# Manual checks: F11 new branches only

Steps to verify the acceptance criteria of [F11](../../docs/requirements.md#f11-new-branches-only) that need the app. `tests/acceptance/branches.sh` covers F11-1 and F11-2.

## Setup

Three repositories cloned from local remotes. `shared-fix` is on `origin` of `admin-web` only, as a teammate would push it, and `old-spike` is a local branch of `api-server`. Run everything in one shell, so the app sees the variable. The last line prints the repositories' directory, which the steps call `<repos>`:

```sh
export QUAS_WORKSPACES_DIR=$(mktemp -d)/workspaces
base=$(mktemp -d)
for r in api-server admin-web docs-site; do
  git init -q --bare -b main "$base/remotes/$r.git"
  git clone -q "$base/remotes/$r.git" "$base/seed/$r" 2>/dev/null
  git -C "$base/seed/$r" commit -q --allow-empty -m init
  git -C "$base/seed/$r" push -q origin main
  git clone -q "$base/remotes/$r.git" "$base/repos/$r"
done
git -C "$base/seed/admin-web" switch -q -c shared-fix
git -C "$base/seed/admin-web" commit -q --allow-empty -m fix
git -C "$base/seed/admin-web" push -q origin shared-fix
git -C "$base/repos/admin-web" fetch -q
git -C "$base/repos/api-server" branch old-spike
echo "$base/repos"
npm run tauri dev
```

## F11-3 The branch input

1. Press `⌘N`, then Tab twice.

Expected: focus goes name, repositories, branch. The branch reads "New branch", its placeholder is "same as the name", and the note under it says it starts from each repository's default branch, or the branch chosen with →.

## F11-4 Warnings while filling in

1. Type `retry` as the name. In the repositories, replace the path with `<repos>/` and choose all three with `↵` `↓` `↵` `↓` `↵`.
2. Press Tab and type `old-spike`.
3. Replace it with `shared-fix`, then with `bad..name`.
4. Clear the branch, so it is `retry` again.

Expected:

- After step 1 the note under the branch is unchanged: `retry` exists nowhere.
- After step 2 the note is replaced by "api-server already has a branch named old-spike; choose another name for the new branch", and Create and `⌘↵` do nothing until it is gone (F11-6).
- In step 3 `shared-fix` warns about "origin of admin-web", and `bad..name` says the name is invalid.
- After step 4 the note is back.

## F11-4 Refusal after fetching

1. In another shell, push `retry` to the remote of `docs-site`: `git -C "$base/seed/docs-site" push -q origin main:retry`.
2. In the dialog, press `⌘↵`.

Expected: no warning showed before `⌘↵`, since `docs-site` had not fetched it. Creating fetches, refuses with "origin of docs-site already has a branch named retry; choose another name for the new branch" under the branch, and creates nothing.

## F11-1 Creating

1. Type `login` as the branch and press `⌘↵`.
2. In the workspace's terminal, run `git -C api-server status -sb | head -1`.

Expected: the workspace is created; `api-server` is on `login` without upstream (`## login`).

## F11-5 Adding repositories

1. Remove `docs-site` from the workspace with `⌘⇧⌫`, then press `⌘⇧A`.
2. Choose `docs-site`.

Expected: under the repositories, "New branch" shows `login` as text that cannot be edited, with the same note. After step 2 there is no warning: removing the worktree also deleted its untouched branch (F13), so `⌘↵` adds `docs-site` back on a new `login`.
