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

## Workspaces

Press `⌘N` in the app, or use the CLI (`quas help`). Repositories are found in `~/repos`, up to three levels down; set `QUAS_REPO_ROOTS` (directories separated by `:`) to search elsewhere.

## Agent status

To see in the app what the agent in each terminal is doing, add Quas's hooks to Claude Code's user settings once:

```sh
target/debug/quas hook install     # quas hook uninstall removes them
```

They only act inside Quas terminals.

## Tests

```sh
cargo test --workspace
cargo build -p quas-cli
tests/acceptance/workspaces.sh
tests/acceptance/hooks.sh
tests/acceptance/repos.sh
```
