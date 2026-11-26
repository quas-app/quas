/**
 * What a kept terminal screen shows again when its tab comes back (F23).
 */

/** What xterm's serialize addon writes before the alternate screen of a full-screen program. */
const ALTERNATE_SCREEN = "\x1b[?1049h";

/** Cursor moves at the end of a screen, which a program made on its way into the alternate screen. */
const TRAILING_MOVES = /(?:\x1b\[[0-9;]*[A-HJKf])+$/;

/**
 * What a terminal tab coming back shows of `screen`, as xterm's serialize
 * addon wrote it (F23-2). A full-screen program's alternate screen is left
 * out: written again, it would switch the new shell into it, below the
 * program's leftovers and without scrollback. Of the lines before it, the
 * one that started the program goes too while it is `running`, as the new
 * shell gets the same command typed (F24-3). Otherwise, with no program
 * running, the prompt the shell was waiting at is left out.
 */
export function shownAgain(screen: string, running: boolean): string {
  const alternate = screen.indexOf(ALTERNATE_SCREEN);
  if (alternate >= 0) {
    const before = screen.slice(0, alternate).replace(TRAILING_MOVES, "");
    return running ? withoutPrompt(before) : before;
  }
  return running ? screen : withoutPrompt(screen);
}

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
