/**
 * The picker's path split at its last `/`: the directory to list, and the
 * text after it that narrows the list. Null when there is no `/` yet.
 */
export function splitPath(path: string): { dir: string; partial: string } | null {
  const slash = path.lastIndexOf("/");
  if (slash < 0) return null;
  return { dir: path.slice(0, slash + 1), partial: path.slice(slash + 1) };
}

/**
 * The path one directory up from `path`, which ends in `/`: `~/repos/acme/`
 * gives `~/repos/`. Null when there is no directory above to go to.
 */
export function parentPath(path: string): string | null {
  if (!path.endsWith("/")) return null;
  const trimmed = path.slice(0, -1);
  const slash = trimmed.lastIndexOf("/");
  return slash < 0 ? null : trimmed.slice(0, slash + 1);
}

/** `path` with the home directory written as `~`. */
export function tildePath(path: string, home: string): string {
  const base = home.replace(/\/+$/, "");
  if (base && (path === base || path.startsWith(base + "/"))) return "~" + path.slice(base.length);
  return path;
}

/**
 * The deepest directory holding every one of `paths`, ending in `/` and
 * written with `~`: where adding repositories to a workspace starts (F10-1).
 * `~/` when there are none.
 */
export function commonParent(paths: string[], home: string): string {
  const parents = paths.map((path) => path.split("/").filter(Boolean).slice(0, -1));
  if (parents.length === 0) return "~/";
  let common = parents[0];
  for (const parent of parents.slice(1)) {
    let same = 0;
    while (same < common.length && same < parent.length && common[same] === parent[same]) same++;
    common = common.slice(0, same);
  }
  return tildePath("/" + common.map((part) => part + "/").join(""), home);
}

/**
 * The picker's path inside a repository's branches, `<dir>/<repo>@<partial>`
 * (F12): the directory holding the repository, its name, and the text after
 * the `@` that narrows its branches. Null when the path has no such `@`.
 */
export function splitStart(path: string): { dir: string; name: string; partial: string } | null {
  for (let at = path.indexOf("@"); at >= 0; at = path.indexOf("@", at + 1)) {
    const head = path.slice(0, at);
    const slash = head.lastIndexOf("/");
    if (slash < 0 || slash === head.length - 1) continue;
    return { dir: head.slice(0, slash + 1), name: head.slice(slash + 1), partial: path.slice(at + 1) };
  }
  return null;
}
