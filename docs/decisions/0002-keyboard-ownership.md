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
- Exception, added with [F7](../requirements.md#f7-tabs): the app takes `⌃Tab` and `⌃⇧Tab` to move between recently used tabs. They are the conventional tab switching keys, and terminal programs rarely tell them apart from `Tab`.

## Consequences

- Terminal programs receive every key except `Cmd` ones and `⌃Tab`/`⌃⇧Tab`, so the app blocks hardly any of an agent's shortcuts.
- App shortcuts are chosen among `Cmd` combinations, apart from the `⌃Tab` exception above, and never use `Option` alone.
