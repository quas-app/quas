# 0003. Core behavior lives in a CLI

- Status: Accepted
- Date: 2026-11-24

## Context

[ADR 0001](0001-tauri-and-web-terminal.md) may be revisited if the web-based terminal falls short. If the app is rebuilt on another stack, as much as possible should carry over: requirements, data formats and tests. Unit tests written in Rust do not carry over; tests that drive a command line do.

Workspaces also need to work from scripts and from agents themselves, not only from the GUI.

## Decision

- Workspace behavior (create, add, list, remove) lives in the `quas-core` crate and is exposed by the `quas` CLI. The GUI links `quas-core` directly instead of spawning the CLI.
- Acceptance tests drive the `quas` binary and use only bash and git (`tests/acceptance/`).

## Consequences

- A rewrite in another language keeps the acceptance tests and must pass them.
- The GUI stays a thin layer over `quas-core`. When the GUI technology is the part that fails, only the GUI is rebuilt.
- The repository is a Cargo workspace: `crates/quas-core`, `crates/quas-cli` (binary `quas`) and `src-tauri` (package `quas-app`).
- GUI-only behavior, such as the terminal in [F1](../requirements.md#f1-terminal-in-the-app), cannot be covered this way and keeps manual checklists.
