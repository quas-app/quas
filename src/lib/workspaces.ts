import { invoke } from "@tauri-apps/api/core";

/** A workspace as `quas list --json` describes it (docs/formats/workspace-layout.md). */
export type Workspace = {
  name: string;
  path: string;
  repos: { name: string; path: string; source: string; branch: string }[];
};

/**
 * A repository a workspace can be made from, with the branch its new branch
 * starts from when not the default one (F12).
 */
export type Repo = { name: string; path: string; start?: string | null };

/** How the CLI and the app's commands name a repository: `<path>[@<start>]`. */
export function repoSpec(repo: Repo): string {
  return repo.start ? `${repo.path}@${repo.start}` : repo.path;
}

/** A branch a new branch can start from, as `quas branches` lists it. */
export type BranchEntry = { name: string; updated: number; default: boolean };

export function repoBranches(path: string): Promise<BranchEntry[]> {
  return invoke<BranchEntry[]>("repo_branches", { path });
}

/** A subdirectory the repository picker lists (F10). */
export type DirEntry = Repo & { kind: "repository" | "directory" };

/** A coding agent a tab can run (docs/decisions/0007-agents-as-data.md). */
export type Agent = { id: string; name: string; command: string[]; reports_status: boolean };

/** The built-in agents; the first is the one a workspace starts with. */
export function listAgents(): Promise<Agent[]> {
  return invoke<Agent[]>("agents_list");
}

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

/**
 * Why `branch` cannot be the new branch of the repositories' worktrees, as
 * far as they know without fetching, or null (F11).
 */
export function branchProblem(repos: string[], branch: string): Promise<string | null> {
  return invoke<string | null>("branch_problem", { repos, branch });
}

/** The subdirectories of `path`, which may start with `~`. */
export function listDirectory(path: string): Promise<DirEntry[]> {
  return invoke<DirEntry[]>("directory_list", { path });
}

/** Why a workspace action failed, and which input it is about. */
export type ActionError = {
  kind: "name" | "branch" | "repository" | "uncommitted" | "other";
  message: string;
};

/** Invokes a workspace command; rejects with an {@link ActionError}. */
async function act<T>(command: string, args: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (cause) {
    const error = cause as Partial<ActionError>;
    throw (error?.kind && error.message ? error : { kind: "other", message: String(cause) }) as ActionError;
  }
}

/** Creates a workspace like `quas new`. */
export function createWorkspace(name: string, repos: string[], branch: string): Promise<Workspace> {
  return act("workspace_create", { name, repos, branch: branch || null });
}

/** Adds repositories to a workspace like `quas add`. */
export function addRepositories(name: string, repos: string[], branch: string): Promise<Workspace> {
  return act("workspace_add", { name, repos, branch: branch || null });
}

/** Names of the workspace's repositories with uncommitted changes. */
export function uncommittedRepos(name: string): Promise<string[]> {
  return act("workspace_uncommitted", { name });
}

/** Removes some repositories from a workspace like `quas rm <name> <repo>...`. */
export function removeRepositories(name: string, repos: string[], force: boolean): Promise<Workspace> {
  return act("workspace_remove_repos", { name, repos, force });
}

/** Removes a workspace like `quas rm`; `force` discards uncommitted changes. */
export function removeWorkspace(name: string, force: boolean): Promise<void> {
  return act("workspace_remove", { name, force });
}

/** Why `name` cannot name a new workspace, or null when it can. */
export function workspaceNameProblem(name: string): Promise<string | null> {
  return invoke<string | null>("workspace_name_problem", { name });
}

export function entryKey(name: string): string {
  return `workspace:${name}`;
}

// Shortcuts match physical keys (`event.code`), so they work whatever the
// input source: with a Korean one, `event.key` for ⌘N is a jamo.
const isPlainCmd = (event: KeyboardEvent) => event.metaKey && !event.altKey && !event.ctrlKey && !event.shiftKey;

/** The entry an app shortcut selects, or undefined when the key is not one. */
export function entryForShortcut(event: KeyboardEvent, entries: Entry[], selected: string): Entry | undefined {
  if (!isPlainCmd(event)) return undefined;
  const digit = /^Digit([1-9])$/.exec(event.code);
  if (digit) return entries[Number(digit[1]) - 1];
  const index = entries.findIndex((entry) => entry.key === selected);
  if (event.key === "ArrowUp") return entries[Math.max(index - 1, 0)];
  if (event.key === "ArrowDown") return entries[Math.min(index + 1, entries.length - 1)];
  return undefined;
}

export function isNewWorkspaceShortcut(event: KeyboardEvent): boolean {
  return isPlainCmd(event) && event.code === "KeyN";
}

/** ⌘B: hide or show the sidebar (F14). */
export function isToggleSidebarShortcut(event: KeyboardEvent): boolean {
  return isPlainCmd(event) && event.code === "KeyB";
}

/**
 * What a sidebar width shortcut asks for (F14): ⌘⌥← narrower, ⌘⌥→ wider,
 * ⌘⌥0 the default width; null for any other key.
 */
export function sidebarWidthShortcut(event: KeyboardEvent): "narrower" | "wider" | "default" | null {
  if (!event.metaKey || !event.altKey || event.ctrlKey || event.shiftKey) return null;
  if (event.code === "ArrowLeft") return "narrower";
  if (event.code === "ArrowRight") return "wider";
  if (event.code === "Digit0") return "default";
  return null;
}

/** ⌘⇧A: add repositories to the selected workspace. */
export function isAddRepositoriesShortcut(event: KeyboardEvent): boolean {
  return event.metaKey && event.shiftKey && !event.altKey && !event.ctrlKey && event.code === "KeyA";
}

/** ⌘⇧⌫: remove repositories from the selected workspace. */
export function isRemoveRepositoriesShortcut(event: KeyboardEvent): boolean {
  return event.metaKey && event.shiftKey && !event.altKey && !event.ctrlKey && event.code === "Backspace";
}

/** ⌘⌫: remove the selected workspace. */
export function isRemoveWorkspaceShortcut(event: KeyboardEvent): boolean {
  return isPlainCmd(event) && event.code === "Backspace";
}

/** Agent status as the backend reports it (docs/formats/agent-hooks.md). */
export type AgentStatus = "working" | "needs-input" | "done" | "none";

export const STATUS_LABELS: Record<Exclude<AgentStatus, "none">, string> = {
  working: "Working",
  "needs-input": "Needs input",
  done: "Done",
};
