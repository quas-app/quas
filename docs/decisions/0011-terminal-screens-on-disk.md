# 0011. What terminals showed is kept on disk, as it was

- Status: Accepted
- Date: 2026-11-26

## Context

Terminal tabs come back after a restart ([F20](../requirements.md#f20-keeping-tabs-across-restarts)) with an empty screen. Keeping what they showed ([F23](../requirements.md#f23-keeping-what-terminals-showed)) means writing a terminal's scrollback somewhere, and terminals show secrets: a token printed by a CLI, an environment dump, a password echoed by mistake. The tab layout is kept in the webview's storage as a window preference ([ADR 0004](0004-layout-as-state.md) keeps workspace state in the directory layout only), which holds a few megabytes and is no place for content.

## Decision

- Each terminal tab's screen, scrollback, working directory and foreground command are kept in one file, `terminals/<id>.json` in the app's data directory (`~/Library/Application Support/<bundle id>/` on macOS). The directory is created readable only by the user (0700) and each file is written that way (0600), through a temporary file and a rename.
- The id is the tab's session, a random UUID it gets when it opens and keeps across restarts with the other kept tab fields ([F20](../requirements.md#f20-keeping-tabs-across-restarts)), the same field agent tabs use for their agent's session ([F22](../requirements.md#f22-agent-tabs-without-setup)). Sessions the hooks report replace only an agent tab's session, so a `claude` run inside a terminal tab with the hooks installed does not change the terminal's id.
- What the terminal showed is kept as it was. Quas does not try to find and remove secrets.
- A tab's file is deleted when the tab closes or its workspace disappears. Files no kept tab refers to are deleted after 30 days, not at once, because the app built for release and the one run with `npm run tauri dev` share the data directory but not the webview's storage, so neither knows all of the other's tabs.

## Alternatives considered

| Alternative | Why not |
|---|---|
| The webview's storage | Limited to a few megabytes for all workspaces, and mixes what terminals showed with window preferences. |
| Remove what looks like a secret | Patterns miss secrets and mangle output that is not one, and a screen that comes back changed is not what was there. |
| A setting to keep nothing | Left out until wanted; terminal apps that restore their contents, such as iTerm2, keep them the same way by default. |
| Encrypt the files with a key in the Keychain | Protects against little that file permissions do not, for another Keychain prompt and more code. |

## Consequences

- Anything a terminal showed lies in the app's data directory until its tab closes, readable by the user and by programs running as the user, like shell history files.
- Closing a tab is how to make sure what it showed is gone.
- The data directory now holds state worth backing up or wiping; uninstalling Quas does not remove it.
