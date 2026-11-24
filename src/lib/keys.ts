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

export type TabAction = "new" | "close" | "next" | "previous";

/**
 * The tab action an app shortcut asks for: ⌘T new, ⌘W close, ⌘⇧] next,
 * ⌘⇧[ previous. Matched by physical key, so any input source works.
 */
export function tabShortcut(event: KeyboardEvent): TabAction | null {
  if (!event.metaKey || event.altKey || event.ctrlKey) return null;
  if (!event.shiftKey && event.code === "KeyT") return "new";
  if (!event.shiftKey && event.code === "KeyW") return "close";
  if (event.shiftKey && event.code === "BracketRight") return "next";
  if (event.shiftKey && event.code === "BracketLeft") return "previous";
  return null;
}
