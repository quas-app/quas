# Workspace layout

The directory layout is the only record of workspaces ([ADR 0004](../decisions/0004-layout-as-state.md)). Any implementation must read and write exactly this layout.

## Directories

```
<workspaces>/               $QUAS_WORKSPACES_DIR, or ~/quas/workspaces
  <workspace>/              one directory per workspace
    <repo>/                 a linked git worktree of a repository
    <repo>/
```

- `<workspace>` matches `[a-z0-9][a-z0-9._-]*`. Other directories in `<workspaces>` are ignored.
- `<repo>` is the name of the repository's top directory. It is unique within a workspace.
- Every subdirectory of a workspace that is a linked git worktree (it has a `.git` file) belongs to the workspace. Other entries are ignored.
- Worktrees are created on one branch, named after the workspace unless another is given. The branch actually checked out is read from each worktree, so users may switch it.
- The repository a worktree belongs to is found through git (`git rev-parse --git-common-dir`), not stored by Quas.

## How a workspace links to its repositories

An example workspace `webhook-retry` spanning two repositories:

```
~/repos/                                  ~/quas/workspaces/
  api-server/          <- source repo       webhook-retry/          <- workspace
    .git/                                     api-server/           <- worktree
      worktrees/                                .git  (file) ---------+
        api-server/  <------------------------------------------------+
  admin-web/           <- source repo         admin-web/            <- worktree
    .git/                                       .git  (file) ---------+
      worktrees/                                                      |
        admin-web/   <------------------------------------------------+
```

- `quas new` and `quas add` run `git worktree add` in each source repository, which creates the worktree directory, its `.git` file and the entry under `.git/worktrees/`.
- `quas list` scans `<workspaces>/*/*` for `.git` files and asks git where each one points. Nothing else is consulted.
- `quas rm` runs `git worktree remove` in each source repository, then deletes the workspace directory. Without `--force` it first refuses if the directory holds other entries (`.DS_Store` aside), so ignored entries are never deleted silently. Each branch is deleted too when all its commits are on another branch, local or remote; otherwise it stays ([F13](../requirements.md#f13-removing-the-branches-workspaces-leave)).

## `quas list --json`

An array of workspaces in the order they were created, oldest first, each with its repositories sorted by name. The order comes from the creation time of each workspace directory, which the file system records; workspaces created at the same time follow by name, and those whose creation time cannot be read come last, by name.

```json
[
  {
    "name": "webhook-retry",
    "path": "/Users/me/quas/workspaces/webhook-retry",
    "repos": [
      {
        "name": "api-server",
        "path": "/Users/me/quas/workspaces/webhook-retry/api-server",
        "source": "/Users/me/repos/api-server",
        "branch": "webhook-retry"
      }
    ]
  }
]
```

| Field | Meaning |
|---|---|
| `name` | Workspace name, the directory name |
| `path` | Workspace directory |
| `repos[].name` | Directory name of the worktree inside the workspace |
| `repos[].path` | Worktree directory |
| `repos[].source` | Top directory of the repository the worktree belongs to |
| `repos[].branch` | Branch checked out in the worktree |

New fields may be added later. Consumers must ignore fields they do not know.
