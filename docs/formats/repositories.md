# Repositories

## `quas repos --json`

The repositories a workspace can be made from ([F5-1](../requirements.md#f5-creating-workspaces-in-the-app)), as an array sorted by name, ignoring case, then by path:

```json
[
  {
    "name": "api-server",
    "path": "/Users/me/repos/acme/api-server"
  }
]
```

| Field | Meaning |
|---|---|
| `name` | Name of the repository's directory. Several repositories may share it. |
| `path` | The repository's top directory |

## Where repositories are searched

```
$QUAS_REPO_ROOTS = ~/repos:~/work        (default: ~/repos)

~/repos/                    level 0   searched
  acme/                     level 1   searched
    api-server/   .git/     level 2   listed, not searched further
    tools/                  level 2   searched
      cli/        .git/     level 3   listed
      deep/                 level 3   checked, not searched further
        repo/     .git/     level 4   not found: deeper than 3
  .archive/                 skipped   hidden
  web/node_modules/         skipped   dependencies (also target, build, dist, vendor)
  api-server-wt/  .git file skipped   a linked worktree, not a repository
```

Anything inside the workspaces directory (`$QUAS_WORKSPACES_DIR`) is skipped too, even when it lies under a root.

New fields may be added later. Consumers must ignore fields they do not know.
