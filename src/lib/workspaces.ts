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
export type BranchEntry = { name: string; updated: number; default: boolean; current: boolean };

export function repoBranches(path: string): Promise<BranchEntry[]> {
  return invoke<BranchEntry[]>("repo_branches", { path });
}

/** A subdirectory the repository picker lists (F10). */
export type DirEntry = Repo & { kind: "repository" | "directory" };

/** A coding agent a tab can run (docs/decisions/0007-agents-as-data.md). */
export type Agent = { id: string; name: string; command: string[]; reports_status: boolean; resume: string[] };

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

/** Whether directory `path` holds a repository at any depth, looked for while its parent is listed (F10-7). */
export function holdsRepository(path: string): Promise<boolean> {
  return invoke<boolean>("directory_holds_repository", { path });
}

/** What has changed in a worktree, and how its branch stands to its upstream (F38). */
export type RepoStatus = {
  staged: number;
  modified: number;
  deleted: number;
  untracked: number;
  upstream: string | null;
  ahead: number;
  behind: number;
};

export function repoStatuses(paths: string[]): Promise<(RepoStatus | null)[]> {
  return invoke<(RepoStatus | null)[]>("repo_statuses", { paths });
}

/** A worktree's state in words, for a tooltip. */
export function describeStatus(status: RepoStatus): string {
  const parts = [
    status.staged && `${status.staged} staged`,
    status.modified && `${status.modified} modified`,
    status.deleted && `${status.deleted} deleted`,
    status.untracked && `${status.untracked} untracked`,
  ].filter(Boolean);
  if (!status.upstream) parts.push("not pushed yet");
  else {
    if (status.ahead) parts.push(`${status.ahead} ahead of ${status.upstream}`);
    if (status.behind) parts.push(`${status.behind} behind ${status.upstream}`);
  }
  return parts.join(", ") || `clean, level with ${status.upstream}`;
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

/**
 * The entry an app shortcut selects, `⌘1`–`⌘9`, or undefined when the key
 * is not one. `⌘↑` `⌘↓` select nothing since F3-8.
 */
export function entryForShortcut(event: KeyboardEvent, entries: Entry[]): Entry | undefined {
  if (!isPlainCmd(event)) return undefined;
  const digit = /^Digit([1-9])$/.exec(event.code);
  if (digit) return entries[Number(digit[1]) - 1];
  return undefined;
}

export function isNewWorkspaceShortcut(event: KeyboardEvent): boolean {
  return isPlainCmd(event) && event.code === "KeyN";
}

/** ⌘⇧A: add repositories to the selected workspace. */
export function isAddRepositoriesShortcut(event: KeyboardEvent): boolean {
  return event.metaKey && event.shiftKey && !event.altKey && !event.ctrlKey && event.code === "KeyA";
}

/** ⌘⇧⌫: remove repositories from the selected workspace. */
export function isRemoveRepositoriesShortcut(event: KeyboardEvent): boolean {
  return event.metaKey && event.shiftKey && !event.altKey && !event.ctrlKey && event.code === "Backspace";
}

/** ⇧⌘E: give the sidebar keyboard focus, or take it back (F39). */
export function isFocusSidebarShortcut(event: KeyboardEvent): boolean {
  return event.metaKey && event.shiftKey && !event.altKey && !event.ctrlKey && event.code === "KeyE";
}

/** ⌘⌫: remove the selected workspace. */
export function isRemoveWorkspaceShortcut(event: KeyboardEvent): boolean {
  return isPlainCmd(event) && event.code === "Backspace";
}
