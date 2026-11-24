# 0001. Build with Tauri and a web-based terminal

- Status: Accepted
- Date: 2026-11-24

## Context

We need a desktop tool that runs coding agents per workspace, where a workspace spans several repositories. Orca, a similar tool, is built on Electron and is heavy. The requirements:

- Lightweight.
- Terminal UIs such as Claude Code render correctly.
- Fully keyboard-driven.
- Can be released under the MIT license, so every dependency must be MIT-compatible.

## Decision

- App shell: Tauri 2 (MIT/Apache-2.0)
- Backend: Rust, with `portable-pty` (MIT) for PTYs
- UI: Svelte and TypeScript, with xterm.js (MIT) for terminal rendering

## Alternatives considered

| Alternative | Why not |
|---|---|
| Electron | Bundles all of Chromium, which conflicts with the lightweight goal. |
| Swift, SwiftUI, SwiftTerm | macOS only, and terminal compatibility is less proven than xterm.js. |
| Go and Bubble Tea TUI on tmux | `Cmd` is unavailable, so app shortcuts need a prefix key and risk clashing with the agent's keys. |

## Consequences

- Using the system webview (WKWebView on macOS) keeps the app small, but terminal performance and input handling depend on the webview.
- Users need no Rust runtime. Rust tooling is needed only to develop and build.

## Revisit when

Revisit this decision if WKWebView cannot meet the acceptance criteria of [T1](../requirements.md#t1-terminal-in-the-app), especially T1-3 (agent rendering), T1-4 (Korean input) and T1-8 (heavy output). Record the failed criteria and their causes in a new ADR.
