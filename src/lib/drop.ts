/**
 * What dropping files on a terminal types (F30).
 */

/** Characters a shell reads in a word, escaped with a backslash as macOS Terminal does. */
const SPECIAL = /[\s\\'"`$&|;<>()[\]{}*?!#~^]/g;

/** `path` as one shell word: each special character after a backslash. */
export function escapedPath(path: string): string {
  return path.replace(SPECIAL, (char) => `\\${char}`);
}

/** The text typed for dropped `paths`: each escaped, separated by spaces and followed by one. */
export function droppedText(paths: string[]): string {
  return paths.length === 0 ? "" : `${paths.map(escapedPath).join(" ")} `;
}
