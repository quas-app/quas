# Manual checks: F9 input source per tab

Steps to verify the acceptance criteria of [F9](../../docs/requirements.md#f9-input-source-per-tab). The English (ABC) and Korean 2-Set input sources must both be enabled.

## Setup

```sh
scripts/sandbox.sh
```

Switch to 2-Set Korean before the app opens its first tab.

## F9-2 New tabs start in English

1. Select `retry` (`⌘1`) if it is not selected.
2. Switch to 2-Set Korean, then press `⌘T`.

Expected: in both steps the menu bar switches to ABC (or U.S.) as soon as the new tab shows.

## F9-1 Switching tabs

1. With "Terminal" shown, check that the menu bar shows ABC.
2. Switch the input source to 2-Set Korean.
3. Press `⌘⇧[` to show "Claude Code", then `⌘⇧]` to show "Terminal" again.
4. Repeat step 3 with `⌃Tab`.

Expected: the menu bar shows ABC whenever "Claude Code" is shown and 2-Set Korean whenever "Terminal" is shown.

## F9-3 Typing

In "Terminal", type `dkssud`, press `⌃Tab` twice, then type ` gktpdy`.

Expected: the prompt reads `안녕 하세요`.

## F9-4 Leaving the app

1. With "Terminal" shown (2-Set Korean), switch to another app and select ABC there.
2. Click Quas's title bar.
3. Press `⌃Tab` twice.

Expected: after step 2 the menu bar shows 2-Set Korean again, and after step 3 "Terminal" is still on 2-Set Korean: the other app's change did not reach what it remembers.
