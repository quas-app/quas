# Manual checks: D1 developing Quas in Quas

Steps to verify the acceptance criteria of [D1](../../docs/development.md#d1-developing-quas-in-quas). They replace the Quas in use, so run them on your own setup, not in the sandbox.

## Setup

Run Quas from this checkout with `npm run tauri dev` in Terminal.app. In Quas, create a workspace `quas-dev` from this repository with `⌘N`, and keep another workspace of a different repository.

## D1-1 The title

Expected: the window title is `Quas — dev: <this checkout>`, with the home directory as `~`. A packaged Quas (`npm run tauri build`) shows `Quas`.

## D1-2 The menu

1. Right-click `quas-dev`, then the other workspace.

2. In `quas-dev`'s checkout, change `origin` to the other form of the same URL (`git remote set-url origin` with SSH for HTTPS, or the other way), right-click `quas-dev` again, then set it back.

Expected: `quas-dev`'s menu starts with Run This as Quas; the other's does not have it. It still does with the origin written the other way.

## D1-5 A broken build

1. In `quas-dev`'s checkout, break `src-tauri/src/lib.rs` on purpose, then choose Run This as Quas on `quas-dev`.

Expected: Quas quits, and the Quas of this checkout comes back with its tabs. The log has the compiler's error, then a line saying it runs this checkout again. Undo the change afterwards.

## D1-7 A checkout without the script

1. In `quas-dev`'s checkout, check out a branch from before D1, then choose Run This as Quas on `quas-dev`.

Expected: the older checkout builds and starts as in D1-3, with the script built into the running Quas. That Quas has no D1: a plain title and no Run This as Quas, so get back by quitting it (`⌘Q`), stopping its `tauri dev` (`lsof -ti tcp:1420 | xargs kill`), and running `npm run tauri dev` from Terminal.app in the checkout from Setup, and switch `quas-dev` back to its branch.

## D1-3, D1-4 Running it

1. Choose Run This as Quas on `quas-dev`.
2. `tail -f ~/quas/workspaces/quas-dev/<checkout>/target/run-as-quas.log` in Terminal.app shows the build.

Expected: Quas quits at once, without asking, and the `npm run tauri dev` in Terminal.app ends. Once built, a new Quas comes back with its tabs, titled after `quas-dev`'s checkout, and `lsof -nP -iTCP:1420` shows Vite serving from it.

## D1-4 Changes restart it

1. In `quas-dev`'s Claude Code tab, ask for a visible change, such as a different text on the empty tab bar.

Expected: Quas shows the change once Claude Code has written it, reloading or restarting by itself.

## D1-6 Keeping the checkout

1. Choose Remove Workspace… on `quas-dev` and confirm.
2. Choose Remove Repositories… on `quas-dev`, choose its checkout and confirm.

Expected: neither removes anything; each says Quas is running from it.
