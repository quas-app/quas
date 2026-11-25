/**
 * The tabs of a workspace and the rules that move between them: groups
 * (F17), the active and shown tabs, the recent order for ⌃Tab (F7), titles
 * (F8, F18) and statuses (F4). Plain data and functions that change it in place,
 * so the page can keep it in reactive state and these rules can be tested
 * without a page.
 */

import type { AgentStatus } from "$lib/workspaces";

/** A tab group: 0 the left one, 1 the right one, which exists while it has tabs. */
export type Group = 0 | 1;

export type Tab = {
  id: number;
  /** What the tab runs, such as "Terminal": the base of its automatic title. */
  base: string;
  /** The automatic title: `base`, numbered when other tabs have it (F8). */
  title: string;
  /** A name given by the user, shown instead of the title (F18). */
  name?: string;
  group: Group;
  status?: AgentStatus;
};

export type Tabs = {
  /** In order: the left group's tabs first, then the right group's. */
  tabs: Tab[];
  /** The tab with the keyboard focus. */
  active: number | null;
  /** The tab each group shows. */
  shown: [number | null, number | null];
  /** Tab ids, most recently used first. */
  recent: number[];
};

/** The order statuses are shown in when tabs differ: the one that needs the user most wins. */
export const URGENCY: AgentStatus[] = ["needs-input", "working", "done"];

export function emptyTabs(): Tabs {
  return { tabs: [], active: null, shown: [null, null], recent: [] };
}

/** The most urgent of `statuses`, if any. */
export function mostUrgent(statuses: (AgentStatus | undefined)[]): AgentStatus | undefined {
  return URGENCY.find((status) => statuses.includes(status));
}

/** The group holding the active tab, which has the keyboard focus. */
export function focusedGroup(state: Tabs): Group {
  return state.tabs.find((tab) => tab.id === state.active)?.group ?? 0;
}

/** What the tab bar shows for a tab: its name, or else its automatic title. */
export function tabLabel(tab: Tab): string {
  return tab.name ?? tab.title;
}

/**
 * `base` when no open tab has that title, else `base` with the smallest
 * number no open tab uses: "Terminal", "Terminal 2", ... Closed tabs free
 * their numbers, and so do renamed ones (F18).
 */
export function tabTitle(base: string, tabs: Tab[]): string {
  const used = new Set(
    tabs
      .filter((tab) => tab.name === undefined)
      .map((tab) =>
        tab.title === base ? 1 : tab.title.startsWith(`${base} `) ? Number(tab.title.slice(base.length + 1)) : 0,
      ),
  );
  let number = 1;
  while (used.has(number)) number++;
  return number === 1 ? base : `${base} ${number}`;
}

/** Marks the tab as the most recently used one. */
export function remember(state: Tabs, id: number) {
  state.recent = [id, ...state.recent.filter((tab) => tab !== id)];
}

/**
 * Adds tab `id`, titled after `base`, in `group` or the focused group, and
 * makes it active. A right group is only made by moving a tab there, so a
 * tab meant for a right group that does not exist goes to the focused one.
 * Returns the group it went to.
 */
export function addTab(state: Tabs, id: number, base: string, group?: Group): Group {
  const focused = focusedGroup(state);
  const wanted = group ?? focused;
  const target = wanted === 1 && !state.tabs.some((tab) => tab.group === 1) ? focused : wanted;
  const tab: Tab = { id, base, title: tabTitle(base, state.tabs), group: target };
  // Last of its group: before the right group's tabs when added to the left.
  const firstRight = state.tabs.findIndex((other) => other.group === 1);
  if (target === 0 && firstRight >= 0) state.tabs.splice(firstRight, 0, tab);
  else state.tabs.push(tab);
  state.active = id;
  state.shown[target] = id;
  remember(state, id);
  return target;
}

/**
 * Makes the tab active and shown in its group. `used` false leaves the
 * recent order alone, for walking it with ⌃Tab. Returns whether it exists.
 */
export function activate(state: Tabs, id: number, used = true): boolean {
  const tab = state.tabs.find((candidate) => candidate.id === id);
  if (!tab) return false;
  state.active = id;
  state.shown[tab.group] = id;
  if (used) remember(state, id);
  return true;
}

/**
 * Removes the tab. Its group shows a neighbor, the next one or else the
 * previous; a left group left empty takes the right group's tabs. When it
 * was active, its group's shown tab becomes active, or the other group's.
 * Returns whether it existed.
 */
export function removeTab(state: Tabs, id: number): boolean {
  const tab = state.tabs.find((candidate) => candidate.id === id);
  if (!tab) return false;
  const group = tab.group;
  const siblings = state.tabs.filter((candidate) => candidate.group === group);
  const index = siblings.indexOf(tab);
  state.tabs.splice(state.tabs.indexOf(tab), 1);
  state.recent = state.recent.filter((other) => other !== id);
  if (state.shown[group] === id) {
    const rest = siblings.filter((candidate) => candidate.id !== id);
    state.shown[group] = rest[Math.min(index, rest.length - 1)]?.id ?? null;
  }
  mergeEmptyGroup(state);
  if (state.active === id) {
    state.active = state.shown[group] ?? state.shown[0] ?? state.shown[1];
    if (state.active !== null) remember(state, state.active);
  }
  return true;
}

/**
 * Moves the active tab to `group`, making the right group if needed. The
 * tab stays active; its old group shows its most recently used other tab,
 * and disappears when empty. Returns whether anything changed.
 */
export function moveActiveToGroup(state: Tabs, group: Group): boolean {
  const tab = state.tabs.find((candidate) => candidate.id === state.active);
  if (!tab || tab.group === group) return false;
  const old = tab.group;
  tab.group = group;
  // Put it where the groups meet: last of the left group, first of the right.
  state.tabs.splice(state.tabs.indexOf(tab), 1);
  const firstRight = state.tabs.findIndex((candidate) => candidate.group === 1);
  state.tabs.splice(firstRight < 0 ? state.tabs.length : firstRight, 0, tab);
  state.shown[group] = tab.id;
  state.shown[old] =
    state.recent.find((id) => state.tabs.some((other) => other.id === id && other.group === old)) ?? null;
  mergeEmptyGroup(state);
  return true;
}

/** With the left group empty, the right group's tabs become the left group. */
function mergeEmptyGroup(state: Tabs) {
  if (state.tabs.some((tab) => tab.group === 0)) return;
  for (const tab of state.tabs) tab.group = 0;
  state.shown = [state.shown[1], null];
}

/** The tab `step` places after (1) or before (-1) the active one, left group first, wrapping around. */
export function cycleTarget(state: Tabs, step: number): number | null {
  if (state.tabs.length === 0) return null;
  const order = [...state.tabs.filter((tab) => tab.group === 0), ...state.tabs.filter((tab) => tab.group === 1)];
  const index = order.findIndex((tab) => tab.id === state.active);
  return order[(index + step + order.length) % order.length].id;
}

/**
 * Names the tab `name`, trimmed (F18). An empty name brings back its
 * automatic title, numbered again among the other tabs. Returns whether the
 * tab exists.
 */
export function renameTab(state: Tabs, id: number, name: string): boolean {
  const tab = state.tabs.find((candidate) => candidate.id === id);
  if (!tab) return false;
  const trimmed = name.trim();
  if (trimmed) {
    // Confirming the automatic title unchanged keeps it automatic, so its
    // number stays taken.
    if (tab.name === undefined && trimmed === tab.title) return true;
    tab.name = trimmed;
    return true;
  }
  delete tab.name;
  tab.title = tabTitle(tab.base, state.tabs.filter((other) => other.id !== id));
  return true;
}
