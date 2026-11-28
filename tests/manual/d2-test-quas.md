# Manual checks: D2 a second Quas for testing

Steps to verify the acceptance criteria of [D2](../../docs/development.md#d2-a-second-quas-for-testing), with a Quas from `npm run tauri dev` in use.

## D2-1, D2-2 Side by side

1. Run `scripts/test-quas.sh start`, then `scripts/test-quas.sh start` again.
2. Once its window shows, select `retry` in it, open a terminal tab and resize the sidebar.
3. Look at the Quas in use.

Expected: the second start refuses. A window titled `Quas Test — dev: <checkout>` shows the sandbox's `retry`. The Quas in use keeps its workspaces, tabs, sidebar width and selection, with nothing of the test Quas's.

4. Started from an agent's shell, open a Claude Code tab in the test Quas.

Expected: Claude Code shows no warning about an inherited session, such as transcript saving being off.

## D2-3 Status and stop

1. Run `scripts/test-quas.sh status`, then `stop`, then `status` again.

Expected: the first prints a process id; after `stop` the test window is gone, `status` prints nothing, and the Quas in use still runs.

## D2-4 Run This as Quas

1. In the test Quas, create a workspace from this repository (D1-2 needs one with Quas's origin), then choose Run This as Quas on it.

Expected: the test Quas comes back as a test Quas from that workspace's checkout; the Quas in use, on port 1420, keeps running.

## D2-5 One window only

1. Run `scripts/ui.sh check`, then `scripts/ui.sh window <test pid>` right after `start` shows the window, `scripts/ui.sh shot <test pid> /tmp/test.png`, and `scripts/ui.sh click <test pid> right 120 140` over a workspace.

Expected: `check` says both permissions are there, or which is missing; the position and size are the test window's, the screenshot shows only it, and the click opens the workspace's menu in the test Quas.
