import { invoke } from "@tauri-apps/api/core";

/** A workspace as `quas list --json` describes it (docs/formats/workspace-layout.md). */
export type Workspace = {
  name: string;
  path: string;
  repos: { name: string; path: string; source: string; branch: string }[];
};

/** A repository a workspace can be made from, as `quas repos --json` lists it. */
export type Repo = { name: string; path: string };

/** A sidebar entry: one workspace. */
export type Entry = {
  key: string;
  name: string;
  /** Directory the terminal starts in. */
  cwd: string;
  workspace: Workspace;
};

export async function listEntries(): Promise<Entry[]> {
  const workspaces = await invoke<Workspace[]>("workspaces_list");
  return workspaces.map((workspace) => ({
    key: `workspace:${workspace.name}`,
    name: workspace.name,
    cwd: workspace.path,
    workspace,
  }));
}

export function listRepos(): Promise<Repo[]> {
  return invoke<Repo[]>("repos_list");
}

/** Why creating a workspace failed, and which input it is about. */
export type CreateError = { kind: "name" | "branch" | "repository" | "other"; message: string };

/** Creates a workspace like `quas new`; rejects with a {@link CreateError}. */
export async function createWorkspace(name: string, repos: string[], branch: string): Promise<Workspace> {
  try {
    return await invoke<Workspace>("workspace_create", { name, repos, branch: branch || null });
  } catch (cause) {
    const error = cause as Partial<CreateError>;
    throw (error?.kind && error.message ? error : { kind: "other", message: String(cause) }) as CreateError;
  }
}

/** Why `name` cannot name a new workspace, or null when it can. */
export function workspaceNameProblem(name: string): Promise<string | null> {
  return invoke<string | null>("workspace_name_problem", { name });
}

export function entryKey(name: string): string {
  return `workspace:${name}`;
}

const isPlainCmd = (event: KeyboardEvent) => event.metaKey && !event.altKey && !event.ctrlKey && !event.shiftKey;

/** The entry an app shortcut selects, or undefined when the key is not one. */
export function entryForShortcut(event: KeyboardEvent, entries: Entry[], selected: string): Entry | undefined {
  if (!isPlainCmd(event)) return undefined;
  if (/^[1-9]$/.test(event.key)) return entries[Number(event.key) - 1];
  const index = entries.findIndex((entry) => entry.key === selected);
  if (event.key === "ArrowUp") return entries[Math.max(index - 1, 0)];
  if (event.key === "ArrowDown") return entries[Math.min(index + 1, entries.length - 1)];
  return undefined;
}

export function isNewWorkspaceShortcut(event: KeyboardEvent): boolean {
  return isPlainCmd(event) && event.key.toLowerCase() === "n";
}

/** Agent status as the backend reports it (docs/formats/agent-hooks.md). */
export type AgentStatus = "working" | "needs-input" | "done" | "none";

export const STATUS_LABELS: Record<Exclude<AgentStatus, "none">, string> = {
  working: "Working",
  "needs-input": "Needs input",
  done: "Done",
};
