# 0004. The directory layout is the only state

- Status: Accepted
- Date: 2026-11-24

## Context

Workspaces are directories of git worktrees. Quas could also record them in a state file, but users and agents will create, move and remove worktrees with plain git as well, and a state file would then drift from what is on disk.

## Decision

There is no state file. A workspace is whatever the layout in [formats/workspace-layout.md](../formats/workspace-layout.md) says: every linked git worktree inside a workspace directory belongs to that workspace. Everything else, such as the repository a worktree belongs to and its branch, is read from git.

```
  rejected: a state file beside the layout     accepted: the layout alone

  workspaces.json    ~/quas/workspaces/        ~/quas/workspaces/
  +------------+       webhook-retry/            webhook-retry/
  | webhook-   |         api-server/               api-server/   --git-->  source repo
  |  retry:    |         admin-web/                admin-web/    --git-->  source repo
  |  api-server|
  |  admin-web |    `git worktree remove` by     the same command simply removes
  +------------+    hand leaves the file stale   a directory Quas no longer lists
```

## Consequences

- Users can manage workspaces with plain git and file tools, and Quas still sees the result. Nothing can go out of sync.
- Any implementation must read and write exactly this layout, which makes it part of the contract alongside the acceptance tests ([ADR 0003](0003-core-as-cli.md)).
- Information that the layout cannot hold, such as a workspace's description or its PRs, will need a format of its own when a feature requires it. That calls for a new decision.
