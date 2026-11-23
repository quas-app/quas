# 0002. The app owns Cmd; the terminal owns everything else

- Status: Accepted
- Date: 2026-11-24

## Context

Doing everything with shortcuts and no mouse is a core requirement. But agents and shells inside the terminal also rely heavily on `Ctrl`, `Option` (Meta) and `Esc` combinations. If app shortcuts and terminal keys overlap, one of them stops working.

## Decision

- Combinations with `Cmd` go to the app and are never sent to the terminal.
- `Ctrl`, `Option` and `Esc` combinations and plain keys all go to the terminal.
- `Option` is sent as Meta (ESC prefix), so app shortcuts never use `Option` without `Cmd`.
- Exception: the app handles `⌘C` and `⌘V` as copy and paste for the terminal.

## Consequences

- Terminal programs receive every key except `Cmd` ones, so the app never blocks an agent's shortcuts.
- App shortcuts are chosen among `Cmd` combinations only, never `Option` alone.
