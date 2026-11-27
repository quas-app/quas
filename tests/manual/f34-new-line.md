# Manual checks: F34 a new line in an agent's input

Steps to verify the acceptance criteria of [F34](../../docs/requirements.md#f34-a-new-line-in-an-agents-input).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. It starts with a Claude Code tab. Open a terminal tab with `⌘T`, `1`.

## F34-1 Claude Code

1. In the Claude Code tab, type `first`, press `⇧↵`, type `second`.
2. Press `↵`.

Expected: step 1 leaves both lines in the input, not sent. Step 2 sends the two-line prompt.

## F34-2 A shell

1. In the terminal tab, type `echo hi` and press `⇧↵`.

Expected: the command runs, as with `↵`.

## F34-3 While composing Korean

1. Switch to Korean, type `안녕` in Claude Code, and press `⇧↵` before anything else.

Expected: `안녕` is finished as typed. A second `⇧↵` starts a new line.
