# Quas

Multi-repo workspaces for coding agents.

## Development

Requires [Rust](https://rustup.rs) and Node.js.

```sh
npm install
npm run tauri dev          # the app
cargo build -p quas-cli    # the CLI, at target/debug/quas
```

To try the app without touching your own repositories and workspaces, run it in a sandbox of throwaway repositories, kept in `~/quas-sandbox` (delete it to start over):

```sh
scripts/sandbox.sh
```

To develop Quas in Quas, run it once with `npm run tauri dev` in a terminal outside Quas, such as Terminal.app, then choose Run This as Quas on a workspace of this repository: Quas restarts from that workspace's checkout and follows its changes from then on. Development builds have this and other features a packaged Quas does not; see [docs/development.md](docs/development.md).

## Workspaces

Press `⌘N` in the app, or use the CLI (`quas help`). In the app, choose repositories by browsing to them: `↑` `↓` move, `→` opens a directory, `↵` chooses a repository. Each worktree gets a new branch from the repository's default branch; `→` on a repository lists its branches, to start from one of them instead.

## Agent status

Agent tabs (`⌘T`, then Claude Code) report what their agent is doing to the app, and resume its conversation after a restart, without setup. The app does not show the status for now. To get the hooks for `claude` typed in a terminal tab too, add them to Claude Code's user settings once:

```sh
target/debug/quas hook install     # quas hook uninstall removes them
```

They only act inside Quas terminals.

## Tests

```sh
cargo test --workspace
npm test                   # front-end rules, such as tabs and shortcuts
cargo build -p quas-cli
tests/acceptance/workspaces.sh
tests/acceptance/hooks.sh
tests/acceptance/branches.sh
```
