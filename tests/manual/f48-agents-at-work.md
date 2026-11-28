# Manual checks: F48 agents at work

Steps to verify the acceptance criteria of [F48](../../docs/requirements.md#f48-agents-at-work).

## Setup

Use two workspaces, `quas` and `login`, each with a Claude Code tab, and in `quas` a second agent tab, `Claude Code 2`.

## F48-1 to F48-3

1. Restart Quas, so the agent tabs resume.
2. In `login`'s `Claude Code`, send `Run sleep 10 with Bash, then say done`, and select `quas` at once.
3. Wait for the turn to end.
4. In `quas`'s `Claude Code 2`, send the same, and select `Claude Code` at once.

Expected:

- After step 1 no entry and no tab shows the ring.
- In step 2 `login`'s entry shows the ring after its name while the agent works.
- After step 3 the ring is gone, and `login` lists a `Done` notification (F47).
- In step 4 `quas`'s entry shows the ring, and so does `Claude Code 2` in the tab bar, until its turn ends.
