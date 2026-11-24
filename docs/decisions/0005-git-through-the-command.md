# 0005. Drive git through the `git` command

- Status: Accepted
- Date: 2026-11-24

## Context

Quas creates, inspects and removes worktrees. It can do so by linking a git library or by running the `git` command that users already have. Quas will be released under the MIT license, so every dependency it ships must be MIT-compatible.

## Decision

Run the `git` command for every git operation. Do not link a git library.

## Alternatives considered

| Alternative | Why not |
|---|---|
| `git2` (libgit2) | libgit2 is GPLv2 with a linking exception. That is usable, but staying clear of copyleft code is simpler. |
| `gix` (gitoxide) | MIT/Apache, but a large dependency, and the `git` command already covers every operation needed. |

## Consequences

- Quas behaves exactly like the user's git, including their configuration, hooks and credentials for `fetch`.
- Git must be installed. Quas reports a clear error when it is missing.
- Each operation starts a process. This is fast enough for the handful of calls a command makes, but bulk queries over many workspaces may need batching later.
- Git's error messages are passed through to the user.
