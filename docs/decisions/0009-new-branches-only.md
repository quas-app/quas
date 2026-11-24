# 0009. Workspaces start new branches only

- Status: Accepted
- Date: 2026-11-24

## Context

Until now a workspace took the branch it was given as it found it in each repository: an existing local branch was checked out, and otherwise a new one started from the default branch. A branch that existed only on `origin`, such as one a teammate pushed, was ignored and a diverging branch of the same name was started, which goes wrong at the first push. Supporting every case in the app needed a branch list and a preview of what happens in each repository, which made the dialog much heavier than the rest of Quas.

## Decision

- A workspace is new work. Every worktree, whether created with the workspace or added later, gets a new branch from its repository's default branch on `origin`, fetched first, or from `HEAD` without `origin`. It tracks nothing until it is pushed. [F12](../requirements.md#f12-choosing-where-a-branch-starts) lets each repository start it from another branch instead; it is still a new branch.
- A branch that already exists in any of the repositories, locally or on `origin`, is refused before anything is created. The message names the repository, so another name can be chosen.
- The app warns about such a branch while the dialog is filled in, from what the repositories know without fetching; creating checks again after fetching.

```
  branch b in repository r
  local b?            -> refuse
  fetch; origin/b?    -> refuse
  otherwise           -> new branch b from origin's default branch (or HEAD)
```

## Consequences

- What a workspace does is the same in every repository and needs no preview.
- Continuing an existing branch, one's own or a teammate's, is not a way to create a workspace. Inside a workspace, `git switch` still works, and Quas reads each worktree's branch as it is ([formats/workspace-layout.md](../formats/workspace-layout.md)).
- Two workspaces cannot use the same branch name, since the first one's branch exists when the second is created.
- A branch left by a removed worktree would block its name. [F13](../requirements.md#f13-removing-the-branches-workspaces-leave) deletes such branches when that loses no commits.
