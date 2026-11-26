/**
 * What a kept terminal screen shows again when its tab comes back (F23).
 */

/**
 * `screen`, as xterm's serialize addon wrote it, without its last line: the
 * line the cursor was on. With the shell waiting there, that line is its
 * prompt, which the new shell draws again, so leaving it would stack one
 * empty prompt per restart. Rows are separated by `\r\n`.
 */
export function withoutPrompt(screen: string): string {
  const end = screen.lastIndexOf("\r\n");
  return end < 0 ? "" : screen.slice(0, end);
}
