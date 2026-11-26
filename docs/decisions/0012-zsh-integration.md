# 0012. zsh reports the command line through Quas's own startup files

- Status: Accepted
- Date: 2026-11-26

## Context

A terminal tab that comes back after a restart offers the command it was running ([F24](../requirements.md#f24-offering-the-command-a-terminal-was-running)). Quas read it from the foreground process's arguments, which is not what was typed when the command is an alias, a function or a pipeline, or a launcher script that `exec`s another program: `testbed` came back as the `uv run --quiet --project ...` it had become, which skips what the launcher does first. Only the shell knows the line as typed.

zsh reads its startup files from `$ZDOTDIR`, or the home directory when it is unset, and runs `preexec` hooks with the command line about to run. Terminal apps with shell integration, such as VS Code's terminal, use the same two.

## Decision

- At start, the app writes four startup files to `shell/zsh` in its data directory. Terminal tabs whose `$SHELL` is zsh start with `ZDOTDIR` set to that directory and `QUAS_USER_ZDOTDIR` to the user's `$ZDOTDIR` when one is set; without one, `ZDOTDIR` is unset again once startup ends.
- Each of Quas's files sources the user's file of the same name with `ZDOTDIR` set to the user's directory, so files that use it find their own, and notes a `ZDOTDIR` the user's `.zshenv` sets. When startup ends, `ZDOTDIR` is the user's again.
- After the user's `.zshrc`, Quas adds two hooks: `preexec` writes the command line, base64-encoded, in an operating system command, `ESC ] 6973 ; command ; <base64> BEL`, and `precmd` writes it empty when the command has ended. The terminal keeps the latest and sends it with what it keeps (F24).
- The process's arguments remain the fallback, for other shells and lines not reported.

```
 Quas's shell/zsh/.zshrc                        the terminal (xterm)
 +---------------------------------------+      +------------------------------+
 | ZDOTDIR=$QUAS_USER_ZDOTDIR            |      | OSC 6973 handler             |
 | source ~/.zshrc  (the user's, as is)  |      |   command = "testbed"        |
 | ZDOTDIR=<Quas's>                      |      |   kept with the screen (F23) |
 | preexec: ESC]6973;command;dGVzdGJlZA==BEL --> |                              |
 | precmd:  ESC]6973;command;BEL ------------->  |   command = none             |
 +---------------------------------------+      +------------------------------+
```

## Alternatives considered

| Alternative | Why not |
|---|---|
| Read the shell's history file | Written at the start of a command only with options the user may not set. |
| Take the line from the screen | Where the prompt ends is unknown without the shell's help. |
| Ask users to add a line to their `.zshrc` | Easy to miss, as installing hooks was ([ADR 0010](0010-hooks-passed-at-launch.md)). |
| Keep reading the process's arguments only | Wrong for every launcher that `exec`s, and for aliases and functions. |

## Consequences

- The user's zsh setup runs as before, from where it is; only `ZDOTDIR` during startup and two hooks are Quas's. A setup that reads `ZDOTDIR` while starting sees the user's directory.
- System files run between the user's see Quas's directory in `ZDOTDIR`. macOS's `/etc/zshrc` puts `HISTFILE` there, so Quas's `.zshrc` moves it back to where it would be without Quas before the user's `.zshrc` runs.
- The hooks start a `base64` process for each command, a few milliseconds.
- Other shells keep the fallback until they get integration of their own.
- Any program writing to the terminal could send the same OSC sequence, such as `less` showing someone else's file, and have its line offered. Lines with control characters are refused and nothing runs without `↵`, so the line is only ever typed, never run.
- A job resumed with `fg` or `bg` reports that builtin, not the job, so such lines fall back to the process's arguments.
