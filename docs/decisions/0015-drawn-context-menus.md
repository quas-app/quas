# 0015. Context menus are drawn by the page

- Status: Accepted
- Date: 2026-11-27

## Context

[F29](../requirements.md#f29-context-menus) opened the system's own context menus through Tauri's menu API, so they looked and behaved like any macOS menu. That is all they can be. An item is a line of text with a key; it cannot show anything else, such as a state, a hint or the look of the rest of Quas. While a menu is open the page waits for it, and nothing about it can be checked from the page. Context menus are about to be improved further, and every improvement runs into these limits.

The new tab menu ([F16](../requirements.md#f16-choosing-a-new-tab-from-a-menu)) is already drawn by the page, with keys, highlighting and the look of Quas, so the page knows how to draw a menu.

## Decision

- Every context menu of Quas (F29-1 to F29-4) is drawn by the page, as one component taking a list of items and separators, each item with its text, its key and its action.
- It looks like the new tab menu, writes keys as [F33](../requirements.md#f33-one-way-of-writing-keys) does, and is used with the pointer or `↑` `↓` `↵` `esc` (F29-6, F29-7).
- Text fields keep the system's menu, which has the editing items macOS gives them.
- The menu bar stays the system's own.

## Alternatives considered

| Alternative | Why not |
|---|---|
| Keep the system's menus | They cannot show more than text and keys, which is what the next improvements need. |
| A separate native window per menu | Draws the same thing with more code, a window to place and focus, and a delay to open. |

## Consequences

- Quas must do what macOS did for free: placing the menu inside the window, closing it on a click outside or when the window goes to the back, and giving focus back.
- A menu cannot reach beyond the window, so near a small window's edge it is moved inside instead.
- The look of the menus is Quas's own and follows the rest of the window, not the system's appearance settings.
