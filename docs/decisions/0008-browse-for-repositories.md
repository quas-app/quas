# 0008. Choose repositories by browsing, not by searching

- Status: Accepted
- Date: 2026-11-24

## Context

Until now Quas found repositories by searching `~/repos`, or the directories in `QUAS_REPO_ROOTS`, three levels deep ([F5-1](../requirements.md#f5-creating-workspaces-in-the-app)). `~/repos` is one person's habit: others keep repositories in `~/src`, `~/code`, `~/Developer` or anywhere else, and would see an empty list. Searching the whole home directory instead would make macOS ask for access to Documents, Desktop and Downloads, and an app started from Finder or the Dock does not see `QUAS_REPO_ROOTS` at all.

## Decision

- Repositories are chosen by browsing: the picker is a path, its list shows the directory the path ends in, and the keys move through it as in a shell or Finder's column view ([F10](../requirements.md#f10-browsing-for-repositories)). Only directories the user opens are read.
- `→` completes the path, not Tab. Tab keeps moving between the dialog's inputs everywhere, so the path is not an exception in the dialogs' keys ([F6-5](../requirements.md#f6-managing-workspaces-in-the-app)), and `↑` `↓` `→` read as Finder's column view. `→` completes only with the cursor at the end of the path, so the path can still be edited.
- `quas repos` and `QUAS_REPO_ROOTS` are removed. The CLI already takes repository paths, which the shell completes.

```
  before                                   after
  QUAS_REPO_ROOTS or ~/repos               ~/                     <- the path
    searched 3 levels at once                repos/        dir
    -> every repository found                src/          dir
    -> fuzzy search over names             ~/repos/acme/          -> opened one level
                                             api-server    repo      at a time
                                             tools/        dir
```

## Consequences

- No setting is needed to find repositories, wherever they live.
- Reaching a repository takes a few keys more than a fuzzy search over all of them. Starting the Add repositories dialog in the directory of the workspace's repositories keeps the common case short; remembering recent directories could follow.
- Listing a directory is a `quas-core` function without a CLI command, so it is covered by unit tests rather than by the bash acceptance tests of [ADR 0003](0003-core-as-cli.md).
