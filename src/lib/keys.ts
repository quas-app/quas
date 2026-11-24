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
