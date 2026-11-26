# Manual checks: F26 confirming quit while programs run

Steps to verify the acceptance criteria of [F26](../../docs/requirements.md#f26-confirming-quit-while-programs-run).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. It has a Claude Code tab; open a terminal tab with `⌘T`, `1`.

## F26-1 Nothing running

1. Press `⌘Q`.

Expected: Quas quits without asking, though Claude Code runs in its tab.

## F26-1, F26-2 A program running

1. Run the sandbox again. In the terminal tab, run `sleep 600`.
2. Press `⌘Q`.
3. Press `esc`.
4. Choose Quas > Quit Quas, then press `⌘↵`.

Expected: step 2 asks, listing `retry › Terminal` with `sleep 600`. Step 3 closes the question and `sleep` still runs. Step 4 asks again and quits.

## F26-2 ⌘Q twice, and closing the window

1. Run the sandbox again, run `sleep 600` in the terminal tab, and press `⌘Q` twice.
2. Run it again, run `sleep 600`, and click the window's close button.

Expected: step 1 quits on the second `⌘Q`. Step 2 asks as `⌘Q` does.

## F26-3 What the terminal showed is kept

1. Run the sandbox again. In the terminal tab, run `seq 1 5; sleep 600`, and right away, within 5 seconds, press `⌘Q` and `⌘↵`.
2. Run the sandbox again.

Expected: the terminal tab shows 1 to 5, and `sleep 600` is typed after the prompt (F24).

## F26-4 No answer from the page

This cannot be brought about by hand: the page would have to hang. It is covered by reading the code (`QUIT_ANSWER_WAIT`).

## F26-5 Tabs survive quitting

1. Run the sandbox, open a terminal tab beside the Claude Code tab, and send Claude Code a prompt.
2. Quit with `⌘Q`, then run the sandbox again.

Expected: both tabs come back, and the Claude Code tab continues its conversation.
