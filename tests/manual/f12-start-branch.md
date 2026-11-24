# Manual checks: F12 choosing where a branch starts

Steps to verify the acceptance criteria of [F12](../../docs/requirements.md#f12-choosing-where-a-branch-starts) that need the app. `tests/acceptance/branches.sh` covers F12-1 and F12-2.

## Setup

Two repositories cloned from local remotes. `api-server` has `release/2.4` and `release/2.3` on `origin` and a local `spike`. Run everything in one shell, so the app sees the variable. The last line prints the repositories' directory, which the steps call `<repos>`:

```sh
export QUAS_WORKSPACES_DIR=$(mktemp -d)/workspaces
base=$(mktemp -d)
for r in api-server admin-web; do
  git init -q --bare -b main "$base/remotes/$r.git"
  git clone -q "$base/remotes/$r.git" "$base/seed/$r" 2>/dev/null
  git -C "$base/seed/$r" commit -q --allow-empty -m init
  git -C "$base/seed/$r" push -q origin main
  git clone -q "$base/remotes/$r.git" "$base/repos/$r"
done
for b in release/2.3 release/2.4; do
  sleep 1  # commit times order the branches
  git -C "$base/seed/api-server" switch -q -c "$b" main
  git -C "$base/seed/api-server" commit -q --allow-empty -m "$b"
  git -C "$base/seed/api-server" push -q origin "$b"
done
git -C "$base/repos/api-server" fetch -q
git -C "$base/repos/api-server" branch spike
echo "$base/repos"
npm run tauri dev
```

## F12-3 Opening a repository's branches

1. Press `⌘N`, type `hotfix`, Tab, and replace the path with `<repos>/`.
2. Press `↓` to highlight `api-server`, then `→`.
3. Type `REL`.
4. Press `→`.
5. Type `2.3`, press `→`.
6. Delete back to `release/`, then press Backspace once more, and once more again.

Expected:

- Before step 2 the highlighted `api-server` row shows `→ branches`.
- After step 2 the path is `<repos>/api-server@`. The list shows `release/`, `main` and `spike`, each with how long ago it was last committed, the newest first; `main` is marked default.
- After step 3 only `release/` is listed, with `rel` highlighted.
- After step 4 the path is `<repos>/api-server@release/` listing `2.4` and `2.3`.
- After step 5 the path is `<repos>/api-server@release/2.3`.
- In step 6 the first Backspace after `release/` goes up to `<repos>/api-server@` with `release/` highlighted, and the next returns to `<repos>/` with `api-server` highlighted.

## F12-4 Choosing a start

1. Press `→`, `→` on `release/`, then `↵` on `2.4`.
2. Press `↵` on `admin-web`.
3. Press `↓`, `→`, `→` on `release/`, then `↵` on `2.3`.
4. Press `→` on `api-server` again and `↵` on `main`.

Expected:

- After step 1 the path is `<repos>/` with `api-server` highlighted; the chip reads `api-server @ release/2.4`, and its row reads `from release/2.4`.
- After step 2 a plain `admin-web` chip is added, and its row reads `from default branch`.
- After step 3 the chip reads `api-server @ release/2.3`; there is still one `api-server` chip.
- After step 4 the chip reads `api-server`, without a start.

## F12-5 Creating

1. Choose `release/2.4` for `api-server` again and press `⌘↵`.
2. In the workspace's terminal, run `git -C api-server log --oneline -1` and `git -C api-server status -sb | head -1`.

Expected: the last commit is `release/2.4`, and the branch is `hotfix` without upstream. `admin-web` is on `hotfix` from `main`.
