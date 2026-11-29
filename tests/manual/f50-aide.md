# Manual checks: F50 Aide (experimental)

Steps to verify the acceptance criteria of [F50](../../docs/requirements.md#f50-aide-experimental). Slack runs cost tokens; each check below needs at most one.

## Setup

Sign in to Claude Code with the claude.ai Slack connector. Have a workspace with a Claude Code tab.

## F50-1, F50-2 Opening and closing

1. Look at the top of the sidebar.
2. Press `⌘/`, then `esc`; press `⇧⌘E`, `↑` until `Aide` is framed, and `↵`; click outside the popup.
3. With the popup open, press `⌘T`, `⌃Tab` and `Tab`.

Expected: `Aide` with `Experimental` centered beside it and `⌘/` at the right. Each way opens and closes the popup over the dimmed workspace. In step 3 nothing happens.

## F50-3, F50-4 Items

1. In the Claude Code tab, send `Say hi`, and while it answers press `⌘/`.
2. Once it answers, close and open Aide again; move with `↓` `↑` and press `↵` on the agent item.

Expected: the answer comes as an `Agent` item with `quas · Claude Code`, its time and first line, tinted until Aide is closed; the sidebar counts it meanwhile. `↵` closes Aide and shows the tab.

## F50-5 to F50-7 Gathering

1. Ask someone to mention you in Slack, or mention yourself, then open Aide and press `R`.
2. Wait for the ring to stop, and press `↵` on the Slack item.
3. Read `~/Library/Application Support/com.example.quas/aide/runs.jsonl`.

Expected: while it runs the header reads `Gathering…` and the sidebar shows a ring. Then the mention is an item with its channel, author and a one-line summary; `↵` opens it in the browser. The header reads `Gathered <time> · next <time>`, ten minutes later, or twenty or thirty after runs that found nothing. The usage line counts the run, and the file has a line for it with its tokens and cost.

## F50-8 Naming

Expected: the popup's button and keys read `Gather now` and `Gather`; only items show `Slack`.
