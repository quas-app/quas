# Development builds

Features for developing Quas itself. They exist only in development builds, the ones `npm run tauri dev` makes, and never in a packaged Quas ([ADR 0014](decisions/0014-development-only-features.md)). Product features are in [requirements.md](requirements.md).

## D1. Developing Quas in Quas

### Goal

Open a workspace holding Quas's own source in Quas, let its agent change the code, and have the Quas in use rebuild and restart with it. `npm run tauri dev` already rebuilds and restarts Quas as its code changes, but it has to run from that workspace's checkout and outside Quas, or restarting Quas would end it too.

### Behavior

```
 Terminal.app, once:  npm run tauri dev   in any checkout of Quas
                          │
                          ▼
 ┌─ Quas — dev: ~/repos/quas ──────────────────────────────┐
 │ quas-login  ◀ right-click > Run This as Quas             │
 └──────────────────────────────────────────────────────────┘
   Quas starts a script in a session of its own, keeps its tabs and quits
   the script, once that Quas is gone:      log: <checkout>/target/run-as-quas.log
     stop the tauri dev on port 1420
     npm install (first time) → cargo build
     build works  → npm run tauri dev   in the workspace's checkout
     build fails  → npm run tauri dev   in the checkout that quit, which comes back
                          │
                          ▼
 ┌─ Quas — dev: ~/quas/workspaces/quas-login/quas ──────────┐
 │ tabs come back, conversations resumed (F20, F22)         │
 │ the agent's changes to this checkout rebuild and restart │
 └──────────────────────────────────────────────────────────┘
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| D1-1 | A development build's window title names the checkout it was built from: `Quas — dev: <checkout>`, with the home directory as `~`. A packaged Quas's title is `Quas`. |
| D1-2 | In a development build, a workspace's context menu starts with Run This as Quas when one of its checkouts has the same `origin` as the checkout Quas was built from, however the remote is written (HTTPS, SSH). A fork thus runs its own workspaces. Other workspaces, and every workspace in a packaged Quas, do not show it. |
| D1-3 | Choosing it quits Quas at once, without asking as Quit does (F26), keeping its tabs as quitting does. Unlike quitting, it leaves the tabs' programs running in quasd for the next Quas (F43-4). |
| D1-4 | Once that Quas has quit, the `tauri dev` serving Vite's port 1420, if any, is stopped, the checkout is built, installing its npm packages first if it has none, and `npm run tauri dev` starts in it, detached from Quas, writing to `<checkout>/target/run-as-quas.log`. The new Quas then rebuilds and restarts as that checkout's code changes. |
| D1-5 | If the checkout fails to build, `npm run tauri dev` starts in the checkout the quit Quas was built from instead, so that Quas comes back, and the log says why the build failed. |
| D1-6 | A development build does not remove the workspace, or the repository of a workspace, holding the checkout it was built from, and says "Quas is running from this workspace; run another as Quas first" or, for a repository, "Quas is running from <repository>; run another as Quas first". |
| D1-7 | The script that does this is the one built into the running Quas, so a checkout without it, such as an older branch, can still run. |

### Out of scope

- Keeping agents running through the restarts: since [F43](requirements.md#f43-programs-that-outlive-a-restart) they run on in quasd.
- Bringing the checkout Quas runs from up to date with `origin`.
- Protecting the checkout from `quas rm` in a terminal; only the app's removal is checked.

### Verification

[tests/manual/d1-quas-in-quas.md](../tests/manual/d1-quas-in-quas.md) has the steps.

## D2. A second Quas for testing

### Goal

Try a change in a running Quas, quitting it, restarting it, crashing it, while the Quas in use goes on untouched. Run from a checkout like any development build, the second Quas has a store, sockets and workspaces of its own, so nothing one does reaches the other.

### Behavior

```
 scripts/test-quas.sh start      in any checkout of Quas
   sandbox      ~/quas-test: four repositories, workspace "retry"
   tauri dev    Vite on port 1430, identifier io.github.quas-app.quas.test
   log          <checkout>/target/test-quas.log
 ┌─ Quas Test — dev: <checkout> ───────────────┐   ┌─ Quas — dev: … ─────────┐
 │ its own store, kept screens, quasd, hooks   │   │ the Quas in use, as is  │
 └─────────────────────────────────────────────┘   └─────────────────────────┘
 scripts/test-quas.sh status     the test Quas's process, if running
 scripts/test-quas.sh stop       stops its tauri dev, and it
 scripts/ui.sh …                 points, clicks, types and takes screenshots
                                 in one process's window, and nowhere else
 touch src/app.html              reloads its page, as Vite reloads it
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| D2-1 | `scripts/test-quas.sh start` runs `npm run tauri dev` from the checkout it is in, in the background and in a session of its own, with Vite on port 1430 (`QUAS_TEST_PORT` to change it), the identifier `io.github.quas-app.quas.test`, the product name `Quas Test`, and workspaces in the sandbox `~/quas-test` (`QUAS_TEST_SANDBOX` to change it), made on first use as `scripts/sandbox.sh` makes its own. It leaves out the environment variables of an agent it was started from (`CLAUDE*`), so the agents in its tabs run as in the Quas in use. It writes to `<checkout>/target/test-quas.log`, and refuses to start while one runs. |
| D2-2 | The test Quas's window title is `Quas Test — dev: <checkout>`. Its webview store, kept screens and the sockets it listens on are its own, so it neither reads nor changes the Quas in use's tabs, sizes or selected workspace. |
| D2-3 | `scripts/test-quas.sh status` prints the test Quas's process id, or nothing; `stop` stops its `tauri dev` and everything it started, and nothing else. |
| D2-4 | Run This as Quas in the test Quas (D1) stops the `tauri dev` serving the test Quas's port, not port 1420, and starts the next one as a test Quas again. |
| D2-5 | `scripts/ui.sh` acts on one process's window only, found in the window list as soon as it shows: `check` says whether the terminal has the permissions it needs, `window <pid>` prints the window's position and size, `click <pid> left|right <x> <y>` clicks at a point of the window, `key <pid> <key> [modifiers]` presses a key, `type <pid> <text>` types text, and `shot <pid> <file>` saves a screenshot of the window. Clicking and pressing first bring that process to the front and do nothing unless it is in front, so input never goes elsewhere. It needs macOS's Accessibility and Screen Recording permissions for the terminal it runs in. |

### Out of scope

Running tests in the test Quas by themselves; the steps are the manual checks' and whoever runs them.

### Verification

[tests/manual/d2-test-quas.md](../tests/manual/d2-test-quas.md) has the steps.

## D3. Releases

### Goal

Anyone can download Quas and install it from a disk image, without building it. Releasing is pushing a tag.

### Behavior

```
 version in src-tauri/tauri.conf.json, package.json, src-tauri/Cargo.toml
 git tag v0.1.0 && git push origin v0.1.0
   GitHub Actions   Release workflow on macOS
   builds           one app for Apple silicon and Intel (universal)
   publishes        release "Quas 0.1.0" with Quas-0.1.0-universal.dmg
                    and how to open an unsigned app
 Actions › Release › Run workflow    builds only, the image kept as the run's artifact
```

### Acceptance criteria

| ID | Criterion |
|---|---|
| D3-1 | Pushing a tag `v<version>` builds Quas for Apple silicon and Intel in one app, packs it in `Quas-<version>-universal.dmg`, and publishes a GitHub release `Quas <version>` with the image, install steps and the changes since the last release. A tag that does not match the version in `src-tauri/tauri.conf.json` fails before building, and publishes nothing. |
| D3-2 | Run by hand, the workflow builds the same image and keeps it as the run's artifact, publishing nothing. |
| D3-3 | The app is signed ad hoc, not by an Apple Developer ID, and not notarized: macOS stops it the first time it opens, and the release and README say how to open it anyway. |

### Out of scope

Signing with a Developer ID and notarizing, until there is an Apple Developer account; updating itself; the CLI, which is still built from source; Homebrew.
