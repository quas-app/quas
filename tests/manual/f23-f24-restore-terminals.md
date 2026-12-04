# Manual checks: F23 keeping what terminals showed, F24 offering the command

Steps to verify the acceptance criteria of [F23](../../docs/requirements.md#f23-keeping-what-terminals-showed) and [F24](../../docs/requirements.md#f24-offering-the-command-a-terminal-was-running).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. Open a terminal tab with `⌘T`, `1`.

## F23-1, F23-2 The screen comes back

1. In the terminal, run `printf '\e[32mgreen\e[0m and plain\n'; seq 1 300`.
2. Wait 5 seconds, quit Quas with `⌘Q`, and run the sandbox again.
3. Select the terminal tab and scroll up.

Expected: the tab shows `green` in green, the numbers up to 300, and above them the command. A new prompt follows on the next line, and the old prompt it replaces is not shown above it. Scrolling up reaches the command.

## F23-1 Agent tabs

1. Look at the Claude Code tab after the restart.

Expected: no restored line: Claude Code draws its own screen when it resumes.

## F24-1 to F24-3 The command and the directory

1. In the terminal tab, run `mkdir -p web && cd web && sleep 600`.
2. Wait 5 seconds, quit and run the sandbox again.

Expected: the tab's new prompt is in `retry/web`, and `sleep 600` is typed after it, not running. `↵` runs it; `⌃C` clears it instead.

## F24-3 An idle shell

1. Press `⌃C` to stop `sleep`, wait 5 seconds, then quit and run the sandbox again.

Expected: nothing is typed after the new prompt.

## F24-4 Scripts

1. In the terminal tab, run `npx --yes http-server -p 8099` or another command started by a `#!` script, wait 5 seconds, quit and run the sandbox again.

Expected: the command typed is the script's path with its arguments, without `node` in front.

## F23-3 Closing deletes

1. Run `ls ~/Library/Application\ Support/io.github.quas-app.quas/terminals/`.
2. Close the terminal tab with `⌘W` and run step 1 again.

Expected: the second listing has one file fewer, and the files are only readable by you (`ls -l` shows `-rw-------`).

## F24-4, F24-5 Launchers, aliases and the user's setup

1. In the terminal tab, run `alias later='sleep 600'`, then `later`.
2. Wait 5 seconds, quit with `⌘Q` and `⌘↵`, and run the sandbox again.
3. In the new shell, run `echo $ZDOTDIR` and check that your prompt, aliases and other settings are there.

Expected: `later` is typed after the prompt, not `sleep 600`. `$ZDOTDIR` is empty, or your own directory if you set one, not Quas's.
