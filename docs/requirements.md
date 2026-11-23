# Requirements

Each feature has acceptance criteria. They describe only what must hold, independent of the implementation technology, so they serve as the checklist if the app is ever rebuilt on a different stack.

## T1. Terminal in the app

### Goal

Use a shell and coding agents (Claude Code and others) inside the app window as in a real terminal. Every later feature comes down to "open a terminal in some directory", so this comes first.

### Acceptance criteria

| ID | Criterion |
|---|---|
| T1-1 | Launching the app shows a terminal filling the window, running the user's login shell (`$SHELL -l`) in the home directory. |
| T1-2 | When launched from Finder or the Dock, the shell's `PATH` matches the one in a regular terminal app. `TERM=xterm-256color` and `COLORTERM=truecolor` are set. |
| T1-3 | Running `claude` shows colors, cursor, input and screen updates the same as in a regular terminal app. |
| T1-4 | Korean IME composition is shown in place, and the shell receives the text as shown: on macOS WebKit, a syllable being composed is sent and replaced with DEL as it grows. Double-width characters such as Hangul take the correct width. |
| T1-5 | Resizing the window changes the terminal's rows and columns, and the running program redraws at the new size. |
| T1-6 | `Ctrl`, `Option` and `Esc` combinations all go to the terminal. `Cmd` combinations go to the app. As a check, `⌘K` writes a line to the app log. Key ownership follows [ADR 0002](decisions/0002-keyboard-ownership.md). |
| T1-7 | `⌘C` copies the selected text, and `⌘V` pastes the clipboard into the terminal. |
| T1-8 | Heavy output such as `yes \| head -n 1000000` does not freeze the app, and `Ctrl-C` stops it immediately. |
| T1-9 | When the shell exits, the terminal shows its exit code, and pressing `Enter` starts a new shell. |

### Out of scope

Tabs, split panes, scrollback search, keeping sessions across app restarts, theme and font settings. Later features cover these.

### Verification

This is GUI behavior, so it is not covered by CLI acceptance tests. The table above is the manual checklist. Parts that can be checked outside the GUI, such as spawning, writing to, reading from and resizing a PTY, get automated tests.
