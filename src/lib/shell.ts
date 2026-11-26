/**
 * What Quas's zsh integration reports (F24-4, docs/decisions/0012-zsh-integration.md).
 */

/** The operating system command number the integration's hooks write. */
export const SHELL_OSC = 6973;

/**
 * The command line an `OSC 6973` payload reports: `command;<base64>` as a
 * command starts, the line decoded as UTF-8, and `command;` once it has
 * ended, which is null, as is anything else.
 */
export function reportedCommand(payload: string): string | null {
  const [kind, encoded] = payload.split(";", 2);
  if (kind !== "command" || !encoded) return null;
  try {
    const bytes = Uint8Array.from(atob(encoded), (char) => char.charCodeAt(0));
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes) || null;
  } catch {
    return null;
  }
}
