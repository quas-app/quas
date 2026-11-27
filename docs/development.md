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
| D1-3 | Choosing it quits Quas at once, without asking as Quit does (F26), keeping its tabs as quitting does. |
| D1-4 | Once that Quas has quit, the `tauri dev` serving Vite's port 1420, if any, is stopped, the checkout is built, installing its npm packages first if it has none, and `npm run tauri dev` starts in it, detached from Quas, writing to `<checkout>/target/run-as-quas.log`. The new Quas then rebuilds and restarts as that checkout's code changes. |
| D1-5 | If the checkout fails to build, `npm run tauri dev` starts in the checkout the quit Quas was built from instead, so that Quas comes back, and the log says why the build failed. |
| D1-6 | A development build does not remove the workspace, or the repository of a workspace, holding the checkout it was built from, and says "Quas is running from this workspace; run another as Quas first" or, for a repository, "Quas is running from <repository>; run another as Quas first". |
| D1-7 | The script that does this is the one built into the running Quas, so a checkout without it, such as an older branch, can still run. |

### Out of scope

- Keeping agents running through the restarts; they resume instead ([backlog](backlog.md)).
- Bringing the checkout Quas runs from up to date with `origin`.
- Protecting the checkout from `quas rm` in a terminal; only the app's removal is checked.

### Verification

[tests/manual/d1-quas-in-quas.md](../tests/manual/d1-quas-in-quas.md) has the steps.
