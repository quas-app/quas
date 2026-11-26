/**
 * Walking the recent order with ⌃Tab (F7-5) and the list it shows (F21).
 * Plain data and a function that steps it, so the page keeps it in
 * reactive state and the rules can be tested without a page.
 */

/** How long ⌃ is held after the first ⌃Tab before the list opens (F21-1). */
export const LIST_DELAY_MS = 200;

export type Switching = {
  /** The workspace whose tabs are walked. */
  entry: string;
  /** Position reached in the workspace's recent order; 0 is where the walk started. */
  index: number;
  /** ⌃Tab and ⌃⇧Tab presses since ⌃ went down. */
  presses: number;
  /** Whether the list is open. */
  listed: boolean;
};

/**
 * The walk after one more ⌃Tab (`step` 1) or ⌃⇧Tab (-1) in `entry`, whose
 * recent order has `count` tabs. A walk in another workspace starts over.
 * The second press opens the list at once; the first leaves it to a timer.
 */
export function stepSwitch(current: Switching | null, entry: string, count: number, step: number): Switching {
  const walk = current?.entry === entry ? current : { entry, index: 0, presses: 0, listed: false };
  const presses = walk.presses + 1;
  return {
    entry,
    index: (walk.index + step + count) % count,
    presses,
    listed: walk.listed || presses >= 2,
  };
}
