# 0013. Two private calls make resizing smooth

- Status: Accepted
- Date: 2026-11-26

## Context

Dragging the line between tab groups, or the sidebar's edge, flickered, then lagged behind other terminal apps built on the same xterm.js, such as Orca, which runs on Chromium ([F27-5](../requirements.md#f27-resizing-the-tab-groups)). Measuring a drag showed where the difference came from:

- xterm's WebGL renderer resizes its canvas, which clears it, and draws it again only at the next animation frame. WebKit painted the cleared canvas in between, a blank frame at every move.
- WebKit draws pages at about 60 frames a second by default, through its "Prefer Page Rendering Updates near 60fps" feature, while the MacBook Pro's display runs at 120 Hz. Every frame took 16.6 ms; the program's redraw reached the screen 17 ms after a resize.
- Quas's own work per move was small: about 1 ms to fit and draw a terminal, 3 ms for the resize to reach the program and its output to come back.

Neither the redraw timing nor the frame rate can be changed through a public API.

## Decision

- Right after fitting a terminal, Quas calls xterm's internal `_core._renderService._renderRows` to draw it in the same frame, before the page is painted.
- At start, Quas turns off WebKit's `PreferPageRenderingUpdatesNear60FPSEnabled` feature for its webview, through `WKPreferences`' private `_features` and `_setEnabled:forFeature:`.
- Each call is guarded: the xterm call is optional chaining inside `try`, and the WebKit messages are sent only when `respondsToSelector:` says they exist. When either is gone, Quas behaves as before, drawing a frame later or at 60 frames a second, and never fails.

After both, a drag drew at 8.3 ms a frame, and the program's redraw reached the screen 7.6 ms after a resize.

## Alternatives considered

| Alternative | Why not |
|---|---|
| Resize terminals only when the drag ends | Their columns stay wrong for as long as the drag lasts; other apps reflow live. |
| Stretch a picture of the terminal while dragging | Text smears, and it is not what other apps do. |
| Delay telling the program its size | Programs then redraw late; the flicker came from the blank canvas, not from them. |
| The DOM renderer instead of WebGL | Slower to draw large outputs, which matter more than resizing. |

## Consequences

- An update of xterm.js or macOS can remove either call; resizing then flickers or runs at 60 frames a second again, and nothing else breaks. Updating xterm.js should include a look at a drag.
- Drawing at 120 frames a second uses somewhat more power while the page animates; an idle terminal draws nothing.
