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
2. Look at `~/Library/Application Support/io.github.quas-app.quas/aide/`.

Expected: the header shows `Aide` and `Experimental` and, with Slack healthy, nothing else; there is no `Gather now`, `R` does nothing, the key bar has no usage line, and the sidebar shows no ring for Aide. Slack items found by the old Claude reading do not show. No `claude -p` runs for Aide, and `items.jsonl` and `runs.jsonl`, if there are any, do not change.

## F50-8 Naming

Expected: no button or key in the popup names a source; items show `Agent` or `Slack`, and only Slack's trouble and invitation lines name Slack.

## F50-11 Slack

Needs a Slack workspace where you can install an app, and someone to message you.

1. Open Settings (`⌘,`) and follow the Slack steps: copy the manifest, create the app from it at api.slack.com, install it and paste the User OAuth Token, make an App-Level Token with `connections:write` and paste it, then press `⌘↵`.
2. Paste a wrong token into a field once, and press `⌘↵`.
3. Have someone send you a direct message, mention you in a channel, reply in a thread you posted in, and post in a channel without mentioning you.
4. Open Aide, highlight each Slack item, press `↵`, then `⇧⌘C`; press `E` on one.
5. Turn Wi-Fi off for two minutes, with Aide open; turn it back on.
6. In Slack's app settings, revoke the user token (or reinstall the app); look at Aide and the sidebar.
7. Quit Quas, have someone send you a direct message and mention you, wait two minutes, and start Quas.
8. In Settings, press `⌘↵` (Replace tokens…), then `⌘⌫` twice.

Expected: step 1 ends with `Connected as @you · workspace` and the footer's `Connected as @you…`. Step 2 shows the refusal under that field and keeps nothing. In step 3 the first three become `#` items in Needs you within seconds, with the place (`dev · Flora`, or only the author for a direct message), the text, and in the preview `Mentioned you` and the like; the plain channel post does not. In step 4 `↵` opens the message in the browser, `⇧⌘C` copies its link, and `E` moves it to Earlier. In step 5 nothing shows for the first minute, then `Slack reconnecting… since …` dim, gone once connected again. In step 6 the header shows `Slack stopped: token refused` in amber with `Fix in Settings ⌘,`, and the sidebar an amber `!` beside Aide, not in its count. In step 7 both messages appear in Aide shortly after Quas connects, once each. Step 8 shows the token fields, then disconnects: `Disconnected.` and `Not connected`.

## F50-12 Invitation

1. Before connecting Slack and before ever opening Settings, open Aide; hide the key bar (`⌥⌘/`) and look again.
2. Open Settings once and close it; open Aide.

Expected: step 1 shows `Slack can show here too · Set up in Settings ⌘,` at the key bar's end, then at the header's end with the key bar hidden; one who used the old Claude reading sees `Slack is no longer read by Claude · …` instead. After step 2 it shows no more.

## F50-3, F50-13 Paging without fn

1. Open Aide with more items than fit and with at least two sections. Press `⌥⇧↓` twice, then `⌥⇧↑`, with the ABC input source, then again with the Korean one.
2. Press `⌥↓`, then `⌥↑`.
3. Look at the key bar, then narrow the window until hints go.

Expected: step 1 moves the highlight a page each time, as `fn↓` `fn↑` do, and the preview follows the highlight without scrolling by itself. Step 2 moves to the next section's first item and back, as before. The key bar reads `Move ↑↓`, `Page ⌥⇧↑↓`, `Section ⌥↑↓`, `Done E`, `Scroll preview ⇧↑↓`; narrowing drops `Scroll preview`, then `Section`, then `Page`.

## F50-3 Holding the preview's scroll key

1. Highlight an item whose text is several times longer than the preview. Press `⇧↓` once, then hold `⇧↓` for about two seconds, let go, and press it once more.

Expected: one press scrolls the preview three lines; held, it starts so and gets faster, never jumping a page at a time; the press after letting go scrolls three lines again.
