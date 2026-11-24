# Quas

Multi-repo workspaces for coding agents.

## Development

Requires [Rust](https://rustup.rs) and Node.js.

```sh
npm install
npm run tauri dev          # the app
cargo build -p quas-cli    # the CLI, at target/debug/quas
```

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
```
