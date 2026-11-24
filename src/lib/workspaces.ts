import { invoke } from "@tauri-apps/api/core";

/** A workspace as `quas list --json` describes it (docs/formats/workspace-layout.md). */
export type Workspace = {
  name: string;
  path: string;
  repos: { name: string; path: string; source: string; branch: string }[];
};

/** A sidebar entry: Home, or a workspace. */
export type Entry = {
  key: string;
  name: string;
  /** Directory the terminal starts in; the home directory when undefined. */
  cwd?: string;
  workspace?: Workspace;
};

export const HOME: Entry = { key: "home", name: "Home" };

export async function listEntries(): Promise<Entry[]> {
  const workspaces = await invoke<Workspace[]>("workspaces_list");
  return [
    HOME,
    ...workspaces.map((workspace) => ({
      key: `workspace:${workspace.name}`,
      name: workspace.name,
      cwd: workspace.path,
      workspace,
    })),
  ];
}

/** The entry an app shortcut selects, or undefined when the key is not one. */
export function entryForShortcut(event: KeyboardEvent, entries: Entry[], selected: string): Entry | undefined {
  if (!event.metaKey || event.altKey || event.ctrlKey || event.shiftKey) return undefined;
  if (/^[0-9]$/.test(event.key)) return entries[Number(event.key)];
  const index = entries.findIndex((entry) => entry.key === selected);
  if (event.key === "ArrowUp") return entries[Math.max(index - 1, 0)];
  if (event.key === "ArrowDown") return entries[Math.min(index + 1, entries.length - 1)];
  return undefined;
}

/** Agent status as the backend reports it (docs/formats/agent-hooks.md). */
export type AgentStatus = "working" | "needs-input" | "done" | "none";

export const STATUS_LABELS: Record<Exclude<AgentStatus, "none">, string> = {
  working: "Working",
  "needs-input": "Needs input",
  done: "Done",
};
