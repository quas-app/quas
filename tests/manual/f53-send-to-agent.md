# Manual checks: F53 Sending an item to an agent

Steps to verify the acceptance criteria of [F53](../../docs/requirements.md#f53-sending-an-item-to-an-agent-experimental). Have a workspace with a Claude Code tab open and idle, and a Slack item in Aide (F50-11).

## F53-1, F53-2, F53-4 An agent's report

1. Have the agent finish a turn, open Aide (`⌘/`) and highlight its Done report; press `A`.
2. Type `Run the tests again`, move to another item and back, then press `⌘↵`.

Expected: the box opens under the report with `Send to <workspace> · Claude Code`; the draft is still there after moving away. `⌘↵` types the text into that tab's prompt and submits it; the agent starts working, and the report's preview says `Sent to … · <time>` with `What was sent`, its row showing `→`.

## F53-2, F53-3 A Slack message

1. Highlight a Slack item and press `A`; press `Tab`, then `↓` and `↑`, then `Tab` again.
2. Type `Look into this` and press `⇧⌘↵`.

Expected: the list shows the open agent tabs, the last one sent to first. `Tab` moves between the list and the box. The chosen tab receives `A Slack message from … in #…, …:`, the message quoted, `Link: …`, then `Look into this`, and the message moves to Earlier.

## F53-4, F53-6 When it is not sent

1. With the agent at work, press `A` on its item and `⌘↵`.
2. Type something into the agent tab's prompt without submitting it, then send to it from Aide.
3. Make the agent ask for a permission, then send to it from Aide.

Expected: nothing is typed into the tab; under the box, in amber: `… is at work. Send when it stops.`, `Something is typed in …'s prompt; clear it there first.`, and `Waiting on a permission prompt. Open the tab to answer.` respectively.
