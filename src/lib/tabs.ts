/**
 * The tabs of a workspace and the rules that move between them: groups
 * (F17), the active and shown tabs, the recent order for ⌃Tab (F7), titles
 * (F8, F18), and what is kept across restarts (F20). Plain data and
 * functions that change it in place, so the page can keep it in reactive
 * state and these rules can be tested without a page.
 */

/** A tab group: 0 the left one, 1 the right one, which exists while it has tabs. */
export type Group = 0 | 1;

export type Tab = {
  id: number;
  /**
   * Its name, set when it opens after what it runs, such as "Terminal",
   * numbered when another tab shows that (F8, F36), and changed only by
   * renaming it (F18).
   */
  name: string;
  group: Group;
  /** Id of the agent it runs; a terminal when undefined. */
  agent?: string;
  /**
   * What the tab continues after a restart: its agent's session, chosen when
   * it opened or as its hooks last reported it (F20, F22), or for a terminal
   * tab the key its screen is kept under (F23).
   */
  session?: string;
  /**
   * The tab's own id, chosen when it opened and never changed, unlike an
   * agent's session after /clear; quasd runs its program under it, so the
   * tab finds its program again after a reload or restart (F20-9, F43-2).
   */
  terminal?: string;
  /** Its terminal's font size in points, when not the default (F31). */
  fontSize?: number;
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

/** A terminal's font sizes in points (F31). */
export const FONT_SIZE = { default: 13, min: 8, max: 32 };

/**
 * The font size after `change`: 1 a point larger, -1 a point smaller, 0
 * back to the default, within FONT_SIZE. Undefined stands for the default,
 * which is not kept.
 */
export function changedFontSize(size: number | undefined, change: -1 | 0 | 1): number | undefined {
  const next = change === 0 ? FONT_SIZE.default : Math.min(Math.max((size ?? FONT_SIZE.default) + change, FONT_SIZE.min), FONT_SIZE.max);
  return next === FONT_SIZE.default ? undefined : next;
}

export function emptyTabs(): Tabs {
  return { tabs: [], active: null, shown: [null, null], recent: [] };
}

/** The group holding the active tab, which has the keyboard focus. */
export function focusedGroup(state: Tabs): Group {
  return state.tabs.find((tab) => tab.id === state.active)?.group ?? 0;
}

/** What the tab bar shows for a tab: its name. */
export function tabLabel(tab: Tab): string {
  return tab.name;
}

/**
 * `wanted` when no label in `taken` is the same, else `wanted` with the
 * smallest number from 2 that makes it different: "server", "server 2", ...
 * Tab labels stay unique within a workspace (F36).
 */
export function uniqueLabel(wanted: string, taken: Iterable<string>): string {
  const used = new Set(taken);
  if (!used.has(wanted)) return wanted;
  let number = 2;
  while (used.has(`${wanted} ${number}`)) number++;
  return `${wanted} ${number}`;
}

/**
 * The name a new tab gets among `tabs`: `wanted`, such as "Terminal", or
 * `wanted` numbered when another tab shows that name (F8, F36). Closed tabs
 * free their numbers, and so do renamed ones (F18).
 */
export function tabTitle(wanted: string, tabs: Tab[]): string {
  return uniqueLabel(wanted, tabs.map(tabLabel));
}

/** Marks the tab as the most recently used one. */
export function remember(state: Tabs, id: number) {
  state.recent = [id, ...state.recent.filter((tab) => tab !== id)];
}

/**
 * Adds tab `id`, named after `named` (tabTitle), in `group` or the focused group, and
 * makes it active. A right group is only made by moving a tab there, so a
 * tab meant for a right group that does not exist goes to the focused one.
 * Returns the group it went to.
 */
export function addTab(state: Tabs, id: number, named: string, group?: Group, agent?: string): Group {
  const focused = focusedGroup(state);
  const wanted = group ?? focused;
  const target = wanted === 1 && !state.tabs.some((tab) => tab.group === 1) ? focused : wanted;
  const tab: Tab = { id, name: tabTitle(named, state.tabs), group: target };
  if (agent !== undefined) tab.agent = agent;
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

/**
 * Moves the active tab one place left (-1) or right (1) in its group, or
 * from the end of its group into the other one, where the groups meet (F45).
 * From the first place of a single group, the other tabs go right instead.
 * Returns whether anything changed: not at either end of two groups, nor
 * with one tab.
 */
export function moveActive(state: Tabs, step: number): boolean {
  const tab = state.tabs.find((candidate) => candidate.id === state.active);
  if (!tab || state.tabs.length < 2) return false;
  const index = state.tabs.indexOf(tab);
  const neighbor = state.tabs[index + step];
  if (neighbor?.group === tab.group) {
    state.tabs[index] = neighbor;
    state.tabs[index + step] = tab;
    return true;
  }
  const other: Group = step > 0 ? 1 : 0;
  if (other !== tab.group) return moveActiveToGroup(state, other);
  // The first tab of a single group stays alone on the left (F45-6).
  return step < 0 && splitOff(state, tab.id, 0);
}

/**
 * Puts tab `id` at place `index` of `group`'s other tabs, last when past
 * them, making the right group if needed, and makes it active (F46-2). The
 * group it leaves shows its most recently used other tab, and disappears
 * when empty. Returns whether it moved.
 */
export function placeTab(state: Tabs, id: number, group: Group, index: number): boolean {
  const tab = state.tabs.find((candidate) => candidate.id === id);
  if (!tab) return false;
  const others = state.tabs.filter((candidate) => candidate.group === group && candidate !== tab);
  const at = Math.max(0, Math.min(index, others.length));
  const old = tab.group;
  if (old === group && state.tabs.filter((candidate) => candidate.group === group).indexOf(tab) === at) return false;
  state.tabs.splice(state.tabs.indexOf(tab), 1);
  tab.group = group;
  const before = others[at];
  const firstRight = state.tabs.findIndex((candidate) => candidate.group === 1);
  const place = before ? state.tabs.indexOf(before) : group === 0 && firstRight >= 0 ? firstRight : state.tabs.length;
  state.tabs.splice(place, 0, tab);
  state.active = id;
  state.shown[group] = id;
  if (old !== group) {
    state.shown[old] =
      state.recent.find((other) => other !== id && state.tabs.some((candidate) => candidate.id === other && candidate.group === old)) ?? null;
  }
  remember(state, id);
  mergeEmptyGroup(state);
  return true;
}

/**
 * Splits a single group of two or more tabs: tab `id` goes alone into the
 * right group (1), or stays alone in the left one (0) with the others moved
 * right in their order, showing the most recently used of them (F45-6,
 * F46-3). Returns whether it split.
 */
export function splitOff(state: Tabs, id: number, side: Group): boolean {
  const tab = state.tabs.find((candidate) => candidate.id === id);
  if (!tab || state.tabs.length < 2 || state.tabs.some((candidate) => candidate.group === 1)) return false;
  if (side === 1) return placeTab(state, id, 1, 0);
  state.tabs.splice(state.tabs.indexOf(tab), 1);
  state.tabs.unshift(tab);
  for (const candidate of state.tabs) if (candidate !== tab) candidate.group = 1;
  state.active = id;
  state.shown = [id, state.recent.find((other) => other !== id) ?? null];
  remember(state, id);
  return true;
}

/**
 * Sends the active tab straight to `group` (F45-7): to the other group, as
 * moveActiveToGroup does, or with a single group to the left, alone, the
 * others moving right (splitOff). Returns whether anything changed.
 */
export function sendActiveTo(state: Tabs, group: Group): boolean {
  const single = !state.tabs.some((tab) => tab.group === 1);
  if (group === 0 && single) return state.active !== null && splitOff(state, state.active, 0);
  return moveActiveToGroup(state, group);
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

/** Why tab `id` cannot be named `name`, trimmed: one another tab of the workspace shows (F36-2). */
export function nameProblem(state: Tabs, id: number, name: string): string | undefined {
  const trimmed = name.trim();
  if (trimmed !== "" && state.tabs.some((other) => other.id !== id && tabLabel(other) === trimmed)) {
    return `Another tab is named ${trimmed}`;
  }
  return undefined;
}

/**
 * Names the tab `name`, trimmed (F18). An empty name, or one another tab
 * shows (nameProblem), changes nothing. Returns whether the tab was renamed.
 */
export function renameTab(state: Tabs, id: number, name: string): boolean {
  const tab = state.tabs.find((candidate) => candidate.id === id);
  if (!tab || name.trim() === "" || nameProblem(state, id, name)) return false;
  tab.name = name.trim();
  return true;
}

/** One tab as kept across restarts (F20): its name, what it runs and how it was arranged. */
export type KeptTab = { name: string; group: Group; agent?: string; session?: string; terminal?: string; fontSize?: number };

/**
 * The kept tab whose program runs under `key`: its own id, or for a tab
 * kept before that was kept, its session, which it ran under (F43, F49-1).
 */
export function keptTabByKey(kept: KeptTabs, key: string): KeptTab | undefined {
  return kept.tabs.find((tab) => (tab.terminal ?? tab.session) === key);
}

/** A workspace's tabs as kept across restarts, the active and shown ones by position. */
export type KeptTabs = { tabs: KeptTab[]; active: number | null; shown: [number | null, number | null] };

/** What to keep of the tabs. */
export function keepTabs(state: Tabs): KeptTabs {
  const position = (id: number | null) => {
    const index = state.tabs.findIndex((tab) => tab.id === id);
    return index < 0 ? null : index;
  };
  return {
    tabs: state.tabs.map((tab) => {
      // Its name as shown, so it comes back as it was (F20-8).
      const kept: KeptTab = { name: tab.name, group: tab.group };
      if (tab.agent !== undefined) kept.agent = tab.agent;
      if (tab.session !== undefined) kept.session = tab.session;
      if (tab.terminal !== undefined) kept.terminal = tab.terminal;
      if (tab.fontSize !== undefined) kept.fontSize = tab.fontSize;
      return kept;
    }),
    active: position(state.active),
    shown: [position(state.shown[0]), position(state.shown[1])],
  };
}

/**
 * Kept tabs read back from storage, or null when `value` is not a usable
 * kept state: storage may hold anything, such as what an older version kept.
 * Older versions kept a tab's `base`, what it ran, and its name only when
 * renamed; such a tab is named after its `base`, numbered in order (F20-8).
 */
export function readKeptTabs(value: unknown): KeptTabs | null {
  if (!value || typeof value !== "object") return null;
  const kept = value as Partial<KeptTabs>;
  if (!Array.isArray(kept.tabs) || kept.tabs.length === 0) return null;
  const text = (item: unknown) => (typeof item === "string" && item ? item : undefined);
  const tabs: KeptTab[] = [];
  for (const item of kept.tabs as (Partial<KeptTab> & { base?: unknown })[]) {
    const name = text(item?.name) ?? text(item?.base);
    if (!name) return null;
    const tab: KeptTab = { name, group: item.group === 1 ? 1 : 0 };
    for (const key of ["agent", "session", "terminal"] as const) {
      const field = text(item[key]);
      if (field) tab[key] = field;
    }
    const size = item.fontSize;
    if (typeof size === "number" && Number.isInteger(size) && size >= FONT_SIZE.min && size <= FONT_SIZE.max && size !== FONT_SIZE.default) {
      tab.fontSize = size;
    }
    tabs.push(tab);
  }
  // The left group comes first and is never empty.
  if (!tabs.some((tab) => tab.group === 0)) for (const tab of tabs) tab.group = 0;
  tabs.sort((a, b) => a.group - b.group);
  // Names kept before they had to be unique, or taken from `base`, may
  // clash: later tabs get a number (F36-4).
  const seen: string[] = [];
  for (const tab of tabs) {
    tab.name = uniqueLabel(tab.name, seen);
    seen.push(tab.name);
  }
  const index = (item: unknown) =>
    typeof item === "number" && Number.isInteger(item) && item >= 0 && item < tabs.length ? item : null;
  const shown = Array.isArray(kept.shown) ? kept.shown : [];
  return { tabs, active: index(kept.active), shown: [index(shown[0]), index(shown[1])] };
}

/**
 * Arranges tabs made from `kept`, in its order with ids `ids`, as they were:
 * their groups and names, and the active and shown tabs. Tabs are made one
 * by one, each becoming active; this puts things back once all exist.
 */
export function arrangeKept(state: Tabs, ids: number[], kept: KeptTabs) {
  const byId = new Map(state.tabs.map((tab) => [tab.id, tab]));
  ids.forEach((id, index) => {
    const tab = byId.get(id);
    if (!tab) return;
    tab.group = kept.tabs[index].group;
    const { name, fontSize } = kept.tabs[index];
    // A tab's name was settled when it opened or was renamed, so it comes
    // back as it was, not numbered again in the order tabs are restored (F20-8).
    tab.name = name;
    if (fontSize !== undefined) tab.fontSize = fontSize;
  });
  // Keep the order the tabs were kept in, left group first.
  state.tabs.sort((a, b) => a.group - b.group || ids.indexOf(a.id) - ids.indexOf(b.id));
  const id = (index: number | null) => (index === null ? undefined : ids[index]);
  const inGroup = (group: Group, candidate: number | undefined) =>
    candidate !== undefined && byId.get(candidate)?.group === group ? candidate : undefined;
  for (const group of [0, 1] as const) {
    const first = state.tabs.find((tab) => tab.group === group)?.id ?? null;
    state.shown[group] = inGroup(group, id(kept.shown[group])) ?? first;
  }
  const active = id(kept.active);
  if (active !== undefined && byId.has(active)) activate(state, active);
  else if (state.shown[0] !== null) activate(state, state.shown[0]);
}
