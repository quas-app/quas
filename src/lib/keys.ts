import type { Group } from "$lib/tabs";

/**
 * The step an arrow key moves a list by: 1 for ↓, -1 for ↑, 0 for any other
 * key or while an input method is composing.
 */
export function arrowStep(event: KeyboardEvent): number {
  if (event.isComposing || event.metaKey) return 0;
  if (event.key === "ArrowDown") return 1;
  if (event.key === "ArrowUp") return -1;
  return 0;
}

/** ⇧F10: open the context menu of what has keyboard focus (F40-1). */
export function isContextMenuKey(event: KeyboardEvent): boolean {
  return event.code === "F10" && event.shiftKey && !event.metaKey && !event.ctrlKey && !event.altKey;
}

export type TabAction = "new" | "rename" | "close" | "next" | "previous";

/**
 * The tab action an app shortcut asks for: ⌘T the new tab menu (F16), ⌘⇧R
 * rename (F18), ⌘W close, ⇧⌘] next, ⇧⌘[ previous (F7-4). Matched by
 * physical key, so any input source works.
 */
export function tabShortcut(event: KeyboardEvent): TabAction | null {
  if (!event.metaKey || event.ctrlKey) return null;
  if (event.altKey) return null;
  if (!event.shiftKey && event.code === "KeyT") return "new";
  if (event.shiftKey && event.code === "KeyR") return "rename";
  if (!event.shiftKey && event.code === "KeyW") return "close";
  if (event.shiftKey && event.code === "BracketRight") return "next";
  if (event.shiftKey && event.code === "BracketLeft") return "previous";
  return null;
}

/**
 * The direction ⌃Tab (1) or ⌃⇧Tab (-1) moves through recently used tabs, or
 * 0 for any other key. The one Ctrl shortcut the app takes from the
 * terminal (docs/decisions/0002-keyboard-ownership.md).
 */
export function recentTabStep(event: KeyboardEvent): number {
  if (!event.ctrlKey || event.metaKey || event.altKey || event.code !== "Tab") return 0;
  return event.shiftKey ? -1 : 1;
}

/**
 * The group ⌥⌘← (0, the left one) or ⌥⌘→ (1, the right one) moves the active
 * tab straight to (F45-7), or null for any other key. Matched by physical
 * key, so any input source works.
 */
export function moveToGroupShortcut(event: KeyboardEvent): Group | null {
  if (!event.metaKey || !event.altKey || event.shiftKey || event.ctrlKey) return null;
  if (event.code === "ArrowLeft") return 0;
  if (event.code === "ArrowRight") return 1;
  return null;
}

/**
 * The places ⇧⌘← (-1) or ⇧⌘→ (1) moves the active tab (F45), or 0 for any
 * other key. Matched by physical key, so any input source works.
 */
export function moveTabStep(event: KeyboardEvent): number {
  if (!event.metaKey || !event.shiftKey || event.altKey || event.ctrlKey) return 0;
  if (event.code === "ArrowLeft") return -1;
  if (event.code === "ArrowRight") return 1;
  return 0;
}

/**
 * How many lines `⇧↑` or `⇧↓` scroll a terminal by: -1 up, 1 down, else 0
 * (F44-1). By the physical key, as an input method such as Korean may
 * report the arrows as `Process`.
 */
export function lineScrollStep(event: KeyboardEvent): number {
  if (!event.shiftKey || event.metaKey || event.ctrlKey || event.altKey) return 0;
  if (event.code === "ArrowUp") return -1;
  if (event.code === "ArrowDown") return 1;
  return 0;
}

/**
 * How many pages `PageUp` or `PageDown` (`fn↑` `fn↓`), with or without `⇧`,
 * scroll a terminal by: -1 up, 1 down, else 0 (F44-2).
 */
export function pageScrollStep(event: KeyboardEvent): number {
  if (event.metaKey || event.ctrlKey || event.altKey) return 0;
  if (event.code === "PageUp") return -1;
  if (event.code === "PageDown") return 1;
  return 0;
}

/** How much faster holding ⇧↑ or ⇧↓ gets: every this many milliseconds, a line more (F44-5). */
const SPEED_UP_MS = 200;
/** The most lines one key repeat scrolls (F44-5). */
const MOST_LINES_PER_REPEAT = 10;

/** Lines each press or key repeat scrolls once the key has been held `heldMs` (F44-5). */
export function linesPerRepeat(heldMs: number): number {
  return Math.min(1 + Math.floor(heldMs / SPEED_UP_MS), MOST_LINES_PER_REPEAT);
}

/**
 * ⇧↵ alone, typed rather than composed: a new line in an agent's input
 * (F34). WebKit ends a composition before the keydown that commits it,
 * which then comes with keyCode 229 rather than isComposing.
 */
export function isShiftEnter(
  event: Pick<KeyboardEvent, "key" | "shiftKey" | "altKey" | "ctrlKey" | "metaKey" | "isComposing" | "keyCode">,
): boolean {
  const composed = event.isComposing || event.keyCode === 229;
  return event.key === "Enter" && event.shiftKey && !event.altKey && !event.ctrlKey && !event.metaKey && !composed;
}

/** Keys pressed alone that make no text: held while the input method types. */
const MODIFIERS = new Set(["Shift", "Control", "Alt", "Meta", "CapsLock"]);

/**
 * Whether xterm.js sends what `event` types itself (F1-4). Not for a key the
 * input method takes (keyCode 229), the input source key (keyCode 0), or a
 * modifier alone, as Shift held for a doubled consonant: the text the input
 * method then inserts must be sent by Quas.
 */
export function xtermTypes(event: KeyboardEvent): boolean {
  return event.keyCode !== 229 && event.keyCode !== 0 && !MODIFIERS.has(event.key);
}

/**
 * How long Claude Code remembers the way its wheel last turned, in
 * milliseconds: a turn the other way within it is taken for a trackpad's
 * bounce and scrolls nothing (F44-7).
 */
export const WHEEL_FLIP_MS = 1500;

/**
 * Wheel turns to send for `turns`, given the way the wheel last turned (-1 up,
 * 1 down, 0 never) and when: one more when the way flips, for Claude Code to
 * drop (F44-7).
 */
export function turnsAfterFlip(turns: number, lastWay: number, lastAt: number, now: number): number {
  const way = Math.sign(turns);
  const flips = lastWay !== 0 && way !== 0 && way !== lastWay && now - lastAt <= WHEEL_FLIP_MS;
  return flips ? turns + way : turns;
}

/**
 * `turns` of the mouse wheel over column `col` and row `row` (from 1), up
 * when negative, as mouse reports in the program's encoding: SGR, or else
 * the default one (F44-7).
 */
export function wheelTurns(turns: number, col: number, row: number, encoding: string): string {
  const button = turns < 0 ? 64 : 65;
  const report =
    encoding === "SGR"
      ? `\x1b[<${button};${col};${row}M`
      : `\x1b[M${String.fromCharCode(32 + button, 32 + Math.min(col, 223), 32 + Math.min(row, 223))}`;
  return report.repeat(Math.abs(turns));
}

/**
 * The way the last vertical wheel report in `data`, sent to a program, turns:
 * -1 up, 1 down, or 0 when it holds none (F44-7). SGR reports only, which
 * Claude Code asks for.
 */
export function wheelWay(data: string): number {
  let way = 0;
  for (const [, code] of data.matchAll(/\x1b\[<(\d+);\d+;\d+M/g)) {
    // 64 marks the wheel, the low two bits its way; modifiers add 4, 8 and 16.
    const button = Number(code);
    if ((button & 64) !== 0 && (button & 128) === 0 && (button & 3) < 2) way = button & 1 ? 1 : -1;
  }
  return way;
}
