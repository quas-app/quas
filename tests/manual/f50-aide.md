# Manual checks: F50 Aide (experimental)

Steps to verify the acceptance criteria of [F50](../../docs/requirements.md#f50-aide-experimental).

## Setup

Have a workspace with a Claude Code tab.

## F50-1, F50-2 Opening and closing

1. Look at the top of the sidebar.
2. Press `⌘/`, then `esc`; press `⇧⌘E`, `↑` until `Aide` is framed, and `↵`; click outside the popup.
3. With the popup open, press `⌘T`, `⌃Tab` and `Tab`.

Expected: `Aide` with `Experimental` centered beside it and `⌘/` at the right. Each way opens and closes the popup over the dimmed workspace. In step 3 nothing happens.

## F50-3, F50-4 Items

1. In the Claude Code tab, send `Say hi`, and while it answers press `⌘/`.
2. Once it answers, close and open Aide again; move with `↓` `↑` and press `↵` on the agent item.

Expected: the answer comes as an `Agent` item with `quas · Claude Code`, its time and first line, tinted until Aide is closed; the sidebar counts it meanwhile. `↵` closes Aide and shows the tab.

## F50-5 to F50-7 No gathering

1. Open Aide, press `R`, and leave Quas running for half an hour.
2. Look at `~/Library/Application Support/com.example.quas/aide/`.

Expected: the header shows only `Aide` and `Experimental`; there is no `Gather now`, `R` does nothing, the key bar has no usage line, and the sidebar shows no ring for Aide. No Slack items show, even ones kept before. No `claude -p` runs for Aide, and `items.jsonl` and `runs.jsonl`, if there are any, do not change.

## F50-8 Naming

Expected: no button or key in the popup names a source; items show `Agent`.
