import { invoke } from "@tauri-apps/api/core";

/**
 * The window's preferences and Aide's state, read from a file in the app's
 * data directory before the page starts and written back on every change,
 * so the app built for release and the one run in development share them
 * (F20-10, docs/decisions/0018-window-state-in-a-file.md). It reads and
 * writes like localStorage, at once, from memory.
 */
const entries = new Map<string, string>();

/** What Quas kept in the webview's storage before the file, moved once. */
const OWN = "quas.";

let writing: Promise<void> | null = null;
let dirty = false;

/** Reads the file, or, before there is one, what the webview's storage holds. */
export async function loadStore(earlier: Storage | undefined = globalThis.localStorage): Promise<void> {
  entries.clear();
  const contents = await invoke<string | null>("store_read").catch(() => null);
  const kept = parse(contents);
  if (kept) {
    for (const [key, value] of Object.entries(kept)) if (typeof value === "string") entries.set(key, value);
    return;
  }
  for (let index = 0; earlier && index < earlier.length; index++) {
    const key = earlier.key(index);
    const value = key?.startsWith(OWN) ? earlier.getItem(key) : null;
    if (key && value !== null) entries.set(key, value);
  }
  persist();
}

function parse(contents: string | null): Record<string, unknown> | null {
  if (!contents) return null;
  try {
    const value = JSON.parse(contents);
    return value && typeof value === "object" && !Array.isArray(value) ? value : null;
  } catch {
    return null;
  }
}

/** Writes everything, one write at a time, the latest last. */
function persist() {
  dirty = true;
  writing ??= (async () => {
    while (dirty) {
      dirty = false;
      await invoke("store_write", { contents: JSON.stringify(Object.fromEntries(entries)) }).catch(() => {});
    }
    writing = null;
  })();
}

/** Resolves once what was changed is written, as before quitting. */
export async function storeWritten(): Promise<void> {
  while (writing) await writing;
}

export const store = {
  getItem: (key: string): string | null => entries.get(key) ?? null,
  setItem(key: string, value: string) {
    if (entries.get(key) === value) return;
    entries.set(key, String(value));
    persist();
  },
  removeItem(key: string) {
    if (entries.delete(key)) persist();
  },
  key: (index: number): string | null => [...entries.keys()][index] ?? null,
  get length() {
    return entries.size;
  },
};
