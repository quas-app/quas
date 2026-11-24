# Quas

Multi-repo workspaces for coding agents.

## Development

Requires [Rust](https://rustup.rs) and Node.js.

```sh
npm install
npm run tauri dev          # the app
cargo build -p quas-cli    # the CLI, at target/debug/quas
```

## Tests

```sh
cargo test --workspace
cargo build -p quas-cli && tests/acceptance/workspaces.sh
```
