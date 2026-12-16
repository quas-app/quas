<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { SvelteSet } from "svelte/reactivity";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    ago,
    hookActivity,
    inWorkspace,
    markRead,
    notifyLeaving,
    readNotices,
    removeNotice,
    removeTab as removeTabNotice,
    resolveNotice,
    resolveTab,
    removeWorkspace as removeWorkspaceNotices,
    clearWorkspace as clearWorkspaceNotices,
    unreadOf,
    toReviewIn,
    withOldReports,
    type Notice,
  } from "$lib/notifications";
  import type { PhysicalPosition } from "@tauri-apps/api/dpi";
  import { droppedText } from "$lib/drop";
  import { store, storeWritten } from "$lib/store";
  import { renderMarkdown } from "$lib/markdown";
  import { copyParts, hintLabel, markCopyable, middleCut, shortUrl, HINT_LABELS } from "$lib/copyable";
  import { tip, tipsWithin } from "$lib/tooltip";
  import "$lib/theme.css";
  import Settings from "$lib/Settings.svelte";
  import { hasReset, isStale, level, pace, readKeptUsage, readUsage, untilReset, usageTip, WINDOW_MS, type Limit, type Usage } from "$lib/usage";
  import { dayLabel, feed, itemKey, readComments, rowTime, sections, slackWhere, SOURCES, withComment, agentPrompt, forwardNote, contextRows, LONG_THREAD, type AgentItem, type FeedItem, type Row, type SlackContext, type SlackFound } from "$lib/aide";
  import { SLACK_APP_LIST_URL } from "$lib/slack";
  import { listen } from "@tauri-apps/api/event";
  import { homeDir } from "@tauri-apps/api/path";
  import AddRepositories from "$lib/AddRepositories.svelte";
  import NewWorkspace from "$lib/NewWorkspace.svelte";
  import RemoveRepositories from "$lib/RemoveRepositories.svelte";
  import RemoveWorkspace from "$lib/RemoveWorkspace.svelte";
  import QuitDialog, { type Running } from "$lib/QuitDialog.svelte";
  import { linesPerRepeat, pageScrollStep, moveTabStep, recentTabStep, tabShortcut, isContextMenuKey } from "$lib/keys";
  import { LIST_DELAY_MS, stepSwitch, type Switching } from "$lib/switcher";
  import {
    activate,
    addTab,
    arrangeKept,
    keepTabs,
    keptTabByKey,
    readKeptTabs,
    changedFontSize,
    cycleTarget,
    FONT_SIZE,
    emptyTabs,
    focusedGroup as groupWithFocus,
    moveActive,
    placeTab,
    splitOff,
    remember,
    removeTab,
    renameTab,
    nameProblem,
    tabLabel,
    type Group,
    type Tab,
    type Tabs,
  } from "$lib/tabs";
  import { mountTerminal, type KeptTerminal, type TerminalHandle } from "$lib/terminal";
  import {
    addRepositories,
    branchProblem,
    createWorkspace,
    listDirectory,
    workspaceNameProblem,
    repoStatuses,
    describeStatus,
    type RepoStatus,
    entryForShortcut,
    entryKey,
    isAddRepositoriesShortcut,
    isNewWorkspaceShortcut,
    isRemoveRepositoriesShortcut,
    isRemoveWorkspaceShortcut,
    isFocusSidebarShortcut,
    listAgents,
    listEntries,
    removeRepositories,
    removeWorkspace,
    uncommittedRepos,
    type Agent,
    type Entry,
    type Workspace,
  } from "$lib/workspaces";

  let entries = $state<Entry[]>([]);
  let selected = $state("");
  let error = $state<string | null>(null);
  // The terminal areas of the two tab groups (F17); a terminal is moved into
  // its tab's group's area when shown.
  const hosts: HTMLDivElement[] = [];
  const GROUPS = [0, 1] as const;

  const current = $derived(entries.find((entry) => entry.key === selected));

  // Each workspace has tabs, each a terminal. A workspace's first tab opens
  // when it is first selected; a tab closes when its program exits.
  // The rules for a workspace's tabs live in $lib/tabs; the page keeps the
  // state reactive and shows the terminals.
  let tabsByEntry = $state<Record<string, Tabs>>({});
  // The terminal behind each tab, kept out of reactive state.
  /**
   * Each tab's terminal. `shell` is the backend's id for it once its program
   * runs, and `changed` says its output changed since it was last kept (F23).
   */
  const panes = new Map<
    number,
    { element: HTMLDivElement; handle: TerminalHandle; entry: string; shell?: number; changed?: boolean }
  >();
  // Which tab each running program belongs to, by backend terminal id.
  const shells = new Map<number, number>();
  let nextTab = 1;
  // The agents tabs can run; a workspace's first tab runs the first one.
  let agents = $state<Agent[]>([]);

  const currentTabs = $derived(current ? tabsByEntry[current.key] : undefined);
  /** The group with the keyboard focus: the active tab's. */
  const focusedGroup = $derived(currentTabs ? groupWithFocus(currentTabs) : 0);


  // Whether the sidebar is hidden (F14): a preference of the window, kept in
  // the browser's storage, which may be unavailable.
  const SIDEBAR_KEY = "quas.sidebarHidden";
  let sidebarHidden = $state(readSidebarHidden());

  function readSidebarHidden(): boolean {
    return readFlag(SIDEBAR_KEY);
  }

  function toggleSidebar() {
    sidebarHidden = !sidebarHidden;
    try {
      store.setItem(SIDEBAR_KEY, String(sidebarHidden));
    } catch {
      // Still toggles; it is only not remembered.
    }
    focusActive();
  }

  // The sidebar's keyboard focus (F39): the highlighted entry's index while
  // the sidebar has it, else null. The highlight moves without selecting.
  let sidebarFocus = $state<number | null>(null);

  // Agent notifications (F47), one history with Aide's (F50-4), kept across restarts.
  const NOTICES_KEY = "quas.notifications";
  /** Where Aide kept agents' reports apart before it shared the notifications' history. */
  const OLD_AIDE_REPORTS_KEY = "quas.aideAgentItems";
  let notices = $state<Notice[]>(readKeptNotices());
  // What "how long ago" is measured from, moved on every half minute.
  let now = $state(Date.now());
  let windowFocused = $state(document.hasFocus());

  function readKeptNotices(): Notice[] {
    let kept: Notice[] = [];
    try {
      kept = readNotices(JSON.parse(store.getItem(NOTICES_KEY) ?? "null"));
    } catch {
      return [];
    }
    // Once: Aide's own reports join the history, and their key goes. A
    // failure here leaves the history as it was, never empty.
    try {
      const old = store.getItem(OLD_AIDE_REPORTS_KEY);
      if (old === null) return kept;
      const merged = withOldReports(kept, JSON.parse(old));
      store.removeItem(OLD_AIDE_REPORTS_KEY);
      return merged;
    } catch {
      return kept;
    }
  }

  $effect(() => {
    const kept = JSON.stringify(notices);
    try {
      store.setItem(NOTICES_KEY, kept);
    } catch {
      // Still shown; it is only not kept.
    }
  });

  // The Dock icon shows what needs the user, the count Aide shows too (F47-7, F50-1).
  $effect(() => {
    const count = aideNew;
    getCurrentWindow()
      .setBadgeCount(count > 0 ? count : undefined)
      .catch(() => {});
  });

  // The tab being looked at, the active one while the window has the focus,
  // reads its notifications; shown in the other group is not enough (F47-2, F47-4).
  $effect(() => {
    if (!windowFocused || !currentTabs || aideShown || settingsShown) return;
    const tab = currentTabs.tabs.find((candidate) => candidate.id === currentTabs?.active);
    if (tab?.terminal) notices = markRead(notices, tab.terminal);
  });

  /** The sidebar's rows, as ↑ ↓ move through them: each workspace, then its notifications (F47-5). */
  const sidebarRows = $derived(
    entries.flatMap((entry) => [
      { entry, notice: null as Notice | null },
      ...inWorkspace(notices, entry.cwd).map((notice) => ({ entry, notice })),
    ]),
  );

  /** The sidebar row of Aide, above the workspaces' rows. */
  const AIDE_ROW = -1;

  /** The sidebar row of a workspace's entry. */
  function entryRow(key: string): number {
    return Math.max(
      sidebarRows.findIndex((row) => row.entry.key === key && !row.notice),
      0,
    );
  }

  /** The tab's unread notification, if any, for its mark in the tab bar (F47-4). */
  function unreadNotice(tab: Tab): Notice | undefined {
    return tab.terminal ? unreadOf(notices, tab.terminal) : undefined;
  }

  /** The name a notification shows: its tab's, while the tab is open, else the one it kept. */
  function noticeTabName(entry: Entry, notice: Notice): string {
    const tab = tabsByEntry[entry.key]?.tabs.find((candidate) => candidate.terminal === notice.terminal);
    return tab ? tabLabel(tab) : notice.tab;
  }

  /** Goes to a notification's workspace and tab, reading it (F47-5). */
  async function openNotice(entry: Entry, notice: Notice) {
    leaveAide();
    if (entry.key !== selected) await select(entry);
    else sidebarFocus = null;
    const tab = tabsByEntry[entry.key]?.tabs.find((candidate) => candidate.terminal === notice.terminal);
    if (tab) activateTab(tab.id);
    else focusActive();
    notices = markRead(notices, notice.terminal);
  }

  // The notification pointed at, else the highlighted one, shown whole
  // beside the sidebar (F47-12).
  let pointedRow = $state<number | null>(null);
  let unpointing: ReturnType<typeof setTimeout> | undefined;
  const popupIndex = $derived(pointedRow ?? sidebarFocus);
  const popupRow = $derived(popupIndex === null ? null : sidebarRows[popupIndex]);
  let popupTop = $state(0);
  let popupLeft = $state(0);

  /** Points at notification row `row`, or, with null, leaves it a moment later, time to reach its popup. */
  function pointNotice(row: number | null) {
    clearTimeout(unpointing);
    if (row !== null) pointedRow = row;
    else unpointing = setTimeout(() => (pointedRow = null), 150);
  }

  $effect(() => {
    const row = popupIndex;
    if (!popupRow?.notice || row === null) return;
    // Level with the card, once it is drawn.
    tick().then(() => {
      const card = document.querySelector(`nav [data-row="${row}"]`)?.getBoundingClientRect();
      const nav = document.querySelector("nav")?.getBoundingClientRect();
      if (!card || !nav) return;
      // Level with the card, but high enough to show a few lines near the bottom.
      popupTop = Math.max(8, Math.min(card.top, window.innerHeight - 240));
      popupLeft = nav.right + 8;
    });
  });

  /** A notification's menu: open it or remove it (F47-5). */
  function noticeContextMenu(event: MouseEvent, entry: Entry, notice: Notice) {
    event.stopPropagation();
    popupMenu(event, [
      { text: "Open", action: () => openNotice(entry, notice) },
      "separator",
      { text: "Done", key: "⌫", action: () => dismissNotice(notice) },
    ]);
  }

  function dismissNotice(notice: Notice) {
    notices = removeNotice(notices, notice);
    // The rows after it move up; the pointer is no longer on what it was.
    pointedRow = null;
    if (sidebarFocus !== null) sidebarFocus = Math.min(sidebarFocus, sidebarRows.length - 1);
  }

  /** Notifies for what an agent tab's hook reported, or reads its notification when it works again (F47-1). */
  /**
   * The tab whose program runs under `key`, opened or only kept for a
   * workspace not opened yet, with its workspace, name and agent (F49-1).
   */
  function tabByKey(key: string): { entry: Entry; name: string; agent?: string } | null {
    for (const entry of entries) {
      const state = tabsByEntry[entry.key];
      if (state) {
        const tab = state.tabs.find((candidate) => candidate.terminal === key);
        if (tab) return { entry, name: tabLabel(tab), agent: tab.agent };
        continue;
      }
      const kept = readKept(entry);
      const tab = kept ? keptTabByKey(kept, key) : undefined;
      if (tab) return { entry, name: tab.name, agent: tab.agent };
    }
    return null;
  }

  // Claude's usage limits (F51), as agent tabs' status lines pass them on,
  // the latest kept across restarts.
  const USAGE_KEY = "quas.claudeUsage";
  let claudeUsage = $state<Usage | null>(readKeptUsageValue());

  function readKeptUsageValue(): Usage | null {
    try {
      return readKeptUsage(JSON.parse(store.getItem(USAGE_KEY) ?? "null"));
    } catch {
      return null;
    }
  }

  $effect(() => {
    const kept = JSON.stringify(claudeUsage);
    try {
      store.setItem(USAGE_KEY, kept);
    } catch {
      // Still shown; it is only not kept.
    }
  });

  /** The limits as the sidebar shows them, a row each (F51-3). */
  const usageRows = $derived.by(() => {
    if (!claudeUsage) return [];
    const usage = claudeUsage;
    const rows: { label: string; limit: Limit; windowMs: number }[] = [];
    if (usage.fiveHour) rows.push({ label: "5h", limit: usage.fiveHour, windowMs: WINDOW_MS.fiveHour });
    if (usage.sevenDay) rows.push({ label: "7d", limit: usage.sevenDay, windowMs: WINDOW_MS.sevenDay });
    const stale = isStale(usage, now);
    return rows.map(({ label, limit, windowMs }) => {
      const reset = hasReset(limit, now);
      return {
        label,
        used: reset ? 0 : Math.min(100, Math.max(0, limit.usedPercent)),
        percent: reset ? "—" : `${Math.round(limit.usedPercent)}%`,
        pace: pace(limit, windowMs, now),
        level: reset ? "calm" : level(limit.usedPercent),
        // The time left holds while stale: the reset time is known.
        left: limit.resetsAt && !reset ? untilReset(limit.resetsAt, now) : "",
        stale,
      };
    });
  });

  /**
   * The limit the key bar shows too (F51-4): one at 90% always, one at 70%
   * while the sidebar, which shows it, is hidden; the fuller first.
   */
  const usageAlert = $derived(
    usageRows
      .filter((row) => !row.stale && (row.level === "hot" || (row.level === "warm" && sidebarHidden)))
      .sort((a, b) => b.used - a.used)[0],
  );


  // Aide (experimental): what may need the user, gathered in a view of its
  // own: agents' reports at once, other sources gathered every so often, with
  // what each gathering cost.
  const AIDE_SEEN_KEY = "quas.aideSeen";
  let aideShown = $state(false);
  /** Settings over the whole window (F52), Aide and all else left as they are under it. */
  let settingsShown = $state(false);
  let settingsPanel = $state<Settings>();

  /** Opens Settings (F52-1); open, it closes only by esc or its button. */
  function openSettings() {
    if (dialog || settingsShown) return;
    closeContextMenu();
    tabMenu = null;
    sidebarFocus = null;
    settingsShown = true;
    settingsSeen = true;
    try {
      store.setItem(SETTINGS_SEEN_KEY, "1");
    } catch {
      // Only shown again next time.
    }
    (document.activeElement as HTMLElement | null)?.blur();
  }

  /** Lifts Settings away; what was under it shows as it was (F52-4). */
  function closeSettings() {
    settingsShown = false;
    focusActive();
  }
  /** The item highlighted in the view, moved with ↑ ↓. */
  let aideFocus = $state(0);
  // The user's own comments on items, in Markdown, kept by item.
  const AIDE_COMMENTS_KEY = "quas.aideComments";
  let aideComments = $state<Record<string, string>>(readKeptComments());
  /** The item whose comment is being written, and what is written so far. */
  let commenting = $state<{ key: string; text: string } | null>(null);
  let commentInput = $state<HTMLTextAreaElement | null>(null);

  function readKeptComments(): Record<string, string> {
    try {
      return readComments(JSON.parse(store.getItem(AIDE_COMMENTS_KEY) ?? "null"));
    } catch {
      return {};
    }
  }

  $effect(() => {
    const kept = JSON.stringify(aideComments);
    try {
      store.setItem(AIDE_COMMENTS_KEY, kept);
    } catch {
      // Still shown; it is only not kept.
    }
  });

  /** Starts writing the highlighted item's comment, from what it has. */
  function startComment() {
    const item = focusedRow?.item;
    if (!item) return;
    const key = itemKey(item);
    commenting = { key, text: aideComments[key] ?? "" };
    tick().then(() => {
      commentInput?.focus({ preventScroll: true });
      // The box is at the end of the preview: scrolled to, whole.
      const preview = document.querySelector(".aide-preview");
      preview?.scrollTo({ top: preview.scrollHeight });
    });
  }

  // Sending an item to an agent (F53): a box under the preview, a target
  // agent tab, drafts kept by item, and what was sent, kept by item.
  /** An agent tab to send to; `id` is -1 while its workspace has not been opened since Quas started. */
  type Target = { key: string; id: number; label: string; entry: string };
  let sending = $state<{ key: string; text: string; target: number; onList: boolean } | null>(null);
  let sendInput = $state<HTMLTextAreaElement | null>(null);
  let sendError = $state("");
  const SEND_DRAFTS_KEY = "quas.aideSendDrafts";
  const SENT_KEY = "quas.aideSent";
  const LAST_TARGET_KEY = "quas.aideLastTarget";
  const SENT_ONCE_KEY = "quas.aideSentOnce";
  let sendDrafts = $state<Record<string, string>>(readJson(SEND_DRAFTS_KEY));
  let aideSent = $state<Record<string, { label: string; key: string; at: number; text: string }>>(readJson(SENT_KEY));
  let sentOnce = $state(Boolean(readJson(SENT_ONCE_KEY).done));
  // Tabs the user typed into since their agent last stopped: nothing is
  // added after what they started writing (F53-4).
  const typedSinceIdle = new Set<string>();
  // Each agent tab's last hook event, to tell a permission prompt (F53-6).
  const lastAgentEvent = new Map<string, { event: string; detail: string }>();

  function readJson(key: string): Record<string, any> {
    try {
      const value = JSON.parse(store.getItem(key) ?? "{}");
      return value && typeof value === "object" && !Array.isArray(value) ? value : {};
    } catch {
      return {};
    }
  }

  function keepJson(key: string, value: unknown) {
    try {
      store.setItem(key, JSON.stringify(value));
    } catch {
      // Only not kept.
    }
  }

  /** The agent tabs open now, as targets: the one sent to last, the workspace's before Aide opened, then the rest. */
  function agentTargets(): Target[] {
    const all: Target[] = [];
    for (const entry of entries) {
      const state = tabsByEntry[entry.key];
      if (state) {
        for (const tab of state.tabs) {
          if (!tab.agent || !tab.terminal || !panes.get(tab.id)) continue;
          all.push({ key: tab.terminal, id: tab.id, label: `${entry.name} · ${tabLabel(tab)}`, entry: entry.key });
        }
        continue;
      }
      // Not opened since Quas started: its agents run on, and open when sent to.
      for (const tab of readKept(entry)?.tabs ?? []) {
        const key = tab.terminal ?? tab.session;
        if (tab.agent && key) all.push({ key, id: -1, label: `${entry.name} · ${tab.name}`, entry: entry.key });
      }
    }
    const last = readJson(LAST_TARGET_KEY).key;
    const rank = (target: (typeof all)[number]) => (target.key === last ? 0 : target.entry === selected ? 1 : 2);
    return all.sort((a, b) => rank(a) - rank(b));
  }

  /** The target an item goes to: its own agent's tab, or one chosen for a message. */
  function targetsFor(item: FeedItem): Target[] {
    if (item.source === "agent") return agentTargets().filter((target) => target.key === item.terminal);
    return agentTargets();
  }

  /** Why an item cannot go to `target` now, in a line, or null (F53-4, F53-6). */
  function sendBlock(target: Target | undefined, item: FeedItem | undefined): string | null {
    if (!target) return item?.source === "agent" ? "Its tab was closed." : "No agent tab is open.";
    if (workingAgents.has(target.key)) return `${target.label} is at work. Send when it stops.`;
    const last = lastAgentEvent.get(target.key);
    if (last && (last.event === "PermissionRequest" || (last.event === "Notification" && /permission/i.test(last.detail)))) {
      return "Waiting on a permission prompt. Open the tab to answer.";
    }
    if (typedSinceIdle.has(target.key)) return `Something is typed in ${target.label}'s prompt; clear it there first.`;
    return null;
  }

  // The chosen target stays in view in its list as it changes.
  $effect(() => {
    if (sending === null) return;
    void sending.target;
    tick().then(() => document.querySelector(".aide-targets .chosen")?.scrollIntoView({ block: "nearest" }));
  });

  /** Opens the box to send the highlighted item to an agent, its draft kept. */
  function startSend() {
    const item = focusedRow?.item;
    if (!item) return;
    endComment(false);
    const key = itemKey(item);
    sendError = "";
    // The first target that can take it now, else the first.
    const ready = targetsFor(item).findIndex((target) => sendBlock(target, item) === null);
    sending = { key, text: sendDrafts[key] ?? "", target: Math.max(ready, 0), onList: false };
    tick().then(() => {
      sendInput?.focus({ preventScroll: true });
      const preview = document.querySelector(".aide-preview");
      preview?.scrollTo({ top: preview.scrollHeight });
    });
  }

  /** Closes the box, its text kept as the item's draft. */
  function endSend() {
    if (sending) {
      sendDrafts = sending.text.trim() ? { ...sendDrafts, [sending.key]: sending.text } : Object.fromEntries(Object.entries(sendDrafts).filter(([key]) => key !== sending!.key));
      keepJson(SEND_DRAFTS_KEY, sendDrafts);
    }
    sending = null;
    sendError = "";
  }

  /** The tab of `target` with its terminal attached, opening its workspace's tabs behind Aide first if they are not yet. */
  async function attachedTab(target: Target): Promise<number | null> {
    const entry = entries.find((candidate) => candidate.key === target.entry);
    if (!entry) return null;
    if (!tabsByEntry[entry.key]) {
      const kept = readKept(entry);
      if (!kept) return null;
      await agentsLoaded;
      if (!tabsByEntry[entry.key]) await restoreTabs(entry, kept);
    }
    const id = tabsByEntry[entry.key]?.tabs.find((tab) => tab.terminal === target.key)?.id;
    if (id === undefined) return null;
    // Its program attaches to the terminal once it reports its id.
    for (let waited = 0; waited < 5000 && panes.get(id)?.shell === undefined; waited += 100) await new Promise((done) => setTimeout(done, 100));
    return panes.get(id)?.shell === undefined ? null : id;
  }

  // A Slack item's context and summary (F54). The context is read when its
  // preview shows and again after a minute; the summary only on S.
  const CONTEXT_FRESH_MS = 60_000;
  const SUMMARIES_KEY = "quas.aideSummaries";
  const THREAD_OPEN_KEY = "quas.aideThreadOpen";
  type Summary = { text: string; total: number; at: number };
  let slackContexts = $state<Record<string, { at: number; loading?: boolean; failed?: boolean; context?: SlackContext }>>({});
  let summaries = $state<Record<string, Summary>>(readJson(SUMMARIES_KEY) as Record<string, Summary>);
  let summaryWork = $state<Record<string, { working: boolean; error?: string }>>({});
  let threadOpen = $state<Record<string, boolean>>(readJson(THREAD_OPEN_KEY) as Record<string, boolean>);

  function loadContext(item: SlackFound) {
    const key = itemKey({ ...item, source: "slack" });
    const known = slackContexts[key];
    if (known && (known.loading || Date.now() - known.at < CONTEXT_FRESH_MS)) return;
    slackContexts[key] = { ...known, at: Date.now(), loading: true };
    invoke<SlackContext>("slack_context", { channel: item.channel, ts: item.ts })
      .then((context) => (slackContexts[key] = { at: Date.now(), context }))
      .catch(() => (slackContexts[key] = { at: Date.now(), context: known?.context, failed: !known?.context }));
  }

  $effect(() => {
    const row = focusedRow;
    if (aideShown && row?.item.source === "slack") {
      const item = row.item;
      untrack(() => loadContext(item));
    }
  });

  /** Makes the item's summary, or makes it again; it goes on while other items are looked at (F54-3). */
  async function summarize(item: SlackFound) {
    const key = itemKey({ ...item, source: "slack" });
    if (summaryWork[key]?.working) return;
    summaryWork[key] = { working: true };
    try {
      const made = await invoke<{ text: string; total: number }>("slack_summarize", { channel: item.channel, ts: item.ts });
      summaries = { ...summaries, [key]: { ...made, at: Date.now() } };
      keepJson(SUMMARIES_KEY, summaries);
      summaryWork[key] = { working: false };
    } catch (error) {
      summaryWork[key] = { working: false, error: String(error) };
    }
  }

  /**
   * Hides a bar's hints marked `data-drop`, lowest first, until the rest fit,
   * so none is cut in the middle; checked as the bar's size or hints change.
   */
  function fitHints(bar: HTMLElement) {
    const fit = () => {
      const droppable = [...bar.querySelectorAll<HTMLElement>("[data-drop]")].sort((a, b) => Number(a.dataset.drop) - Number(b.dataset.drop));
      for (const hint of droppable) hint.hidden = false;
      for (const hint of droppable) {
        if (bar.scrollWidth <= bar.clientWidth) break;
        hint.hidden = true;
      }
    };
    const resized = new ResizeObserver(fit);
    resized.observe(bar);
    const changed = new MutationObserver(fit);
    changed.observe(bar, { childList: true, subtree: true, characterData: true });
    fit();
    return { destroy: () => (resized.disconnect(), changed.disconnect()) };
  }

  /** The item's context once it shows in the preview, with the item in it; S and T act only then. */
  function shownContext(item: SlackFound): SlackContext | null {
    const context = slackContexts[itemKey({ ...item, source: "slack" })]?.context;
    return context && context.lines.some((line) => line.ts === item.ts) ? context : null;
  }

  /** Whether the item's context has lines folded away, so T has something to open or fold. */
  function foldsThread(item: SlackFound): boolean {
    const context = shownContext(item);
    return !!context && contextRows(context, item.ts, false).some((row) => "more" in row);
  }

  /** Opens or folds the item's whole context, remembered per item. */
  function toggleThread(key: string) {
    threadOpen = { ...threadOpen, [key]: !threadOpen[key] };
    if (!threadOpen[key]) delete threadOpen[key];
    keepJson(THREAD_OPEN_KEY, threadOpen);
  }

  /** How many replies came after the item's summary was made. */
  function newSince(key: string): number {
    const summary = summaries[key];
    const context = slackContexts[key]?.context;
    return summary && context?.thread ? Math.max(0, context.total - summary.total) : 0;
  }

  /** A context line's time: the hour, or the day when not today. */
  function contextTime(ts: string): string {
    const date = new Date(Number(ts) * 1000);
    if (date.toDateString() === new Date(now).toDateString()) return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
    return date.toLocaleDateString([], { month: "short", day: "numeric" });
  }

  /** Types the item and the instruction into the target agent's prompt and submits it (F53-4). */
  async function send(markDone: boolean) {
    const row = focusedRow;
    if (!sending || !row || itemKey(row.item) !== sending.key) return;
    if (!sending.text.trim()) return void (sendError = "Write what the agent should do.");
    const target = targetsFor(row.item)[sending.target];
    const blocked = sendBlock(target, row.item);
    if (blocked || !target) return void (sendError = blocked ?? "");
    const id = await attachedTab(target);
    const handle = id === null ? undefined : panes.get(id)?.handle;
    if (!handle || !sending) return void (sendError = "Its tab could not be opened.");
    const text = agentPrompt(row.item, sending.text, slackContexts[sending.key]?.context);
    handle.paste(text);
    // Return once the paste has landed, so it submits the whole of it.
    setTimeout(() => handle.write("\r"), 80);
    typedSinceIdle.delete(target.key);
    aideSent = { ...aideSent, [sending.key]: { label: target.label, key: target.key, at: Date.now(), text } };
    keepJson(SENT_KEY, aideSent);
    keepJson(LAST_TARGET_KEY, { key: target.key });
    // The thread's later replies go to the agent it was sent to (F56-5).
    const sentTo = entries.find((entry) => entry.key === target.entry);
    if (row.item.source === "slack" && sentTo) keepThreadWorkspace(threadOf(row.item), { workspace: sentTo.name, terminal: target.key, at: Date.now(), sent: true });
    sentOnce = true;
    keepJson(SENT_ONCE_KEY, { done: true });
    sendDrafts = Object.fromEntries(Object.entries(sendDrafts).filter(([key]) => key !== sending!.key));
    keepJson(SEND_DRAFTS_KEY, sendDrafts);
    sending = null;
    sendError = "";
    if (markDone) resolveRow(true);
  }

  // A workspace proposed for a Slack thread, then made and sent the thread
  // (F56). One per thread: its other messages go to the workspace made.
  const THREAD_WORKSPACES_KEY = "quas.aideThreadWorkspaces";
  const AGENT_READY_MS = 30_000;
  type WorkspaceDraft = { name: string; branch: string; repos: string[]; instruction: string; why: string; notes: string[] };
  // `sent` marks a thread tied by sending one of its messages with A (F53), not made with W.
  type ThreadWorkspace = { workspace: string; terminal: string; at: number; repos?: string[]; branch?: string; sent?: boolean };
  let threadWorkspaces = $state<Record<string, ThreadWorkspace>>(readJson(THREAD_WORKSPACES_KEY) as Record<string, ThreadWorkspace>);
  let workspaceDrafts = $state<Record<string, WorkspaceDraft>>({});
  let proposing = $state<Record<string, { working: boolean; error?: string }>>({});
  // The thread whose box shows, and what making it has come to.
  let workspaceBox = $state<string | null>(null);
  // Making it: 0 creating, 1 opening Claude Code, 2 sending; an error stops it at its step.
  let workspaceStep = $state<{ thread: string; phase: number; error?: string } | null>(null);
  let instructionOpen = $state(false);
  let workspaceError = $state("");
  let repoChoices = $state<{ name: string; path: string }[]>([]);

  /** The thread an item is in, `<channel>:<first message>`: as its link names it, else as its context says. */
  function threadOf(item: SlackFound): string {
    const linked = /[?&]thread_ts=([\d.]+)/.exec(item.link)?.[1];
    const context = slackContexts[itemKey({ ...item, source: "slack" })]?.context;
    const root = linked ?? (context?.thread ? (context.lines.find((line) => line.n === 0)?.ts ?? item.ts) : item.ts);
    return `${item.channel}:${root}`;
  }

  /** The workspace made for a thread, while it is there. */
  function threadWorkspace(thread: string): { entry: Entry; terminal: string; repos: string[]; branch: string; created: boolean } | null {
    const made = threadWorkspaces[thread];
    const entry = made && entries.find((candidate) => candidate.name === made.workspace);
    return entry ? { entry, terminal: agentTabOf(entry, made.terminal), repos: made.repos ?? entry.workspace.repos.map((repo) => repo.name), branch: made.branch ?? entry.workspace.repos[0]?.branch ?? "", created: !made.sent } : null;
  }

  /**
   * The key of the workspace's agent tab that was made for the thread: the
   * one under `kept`, which a tab keeps as its session when its program runs
   * again under a new key, else its first agent tab.
   */
  function agentTabOf(entry: Entry, kept: string): string {
    const tabs: { agent?: string | null; terminal?: string | null; session?: string | null }[] = tabsByEntry[entry.key]?.tabs ?? readKept(entry)?.tabs ?? [];
    const agentTabs = tabs.filter((tab) => tab.agent && tab.terminal);
    const tab = agentTabs.find((each) => each.terminal === kept) ?? agentTabs.find((each) => each.session === kept) ?? agentTabs[0];
    return tab?.terminal ?? kept;
  }

  /** Keeps what was made for a thread, so its other messages go to it. */
  function keepThreadWorkspace(thread: string, made: ThreadWorkspace) {
    threadWorkspaces = { ...threadWorkspaces, [thread]: made };
    keepJson(THREAD_WORKSPACES_KEY, threadWorkspaces);
    followThreads();
  }

  /** Has Slack count the threads with workspaces as the user's, so their replies come (F56-5). */
  function followThreads() {
    const threads = Object.keys(threadWorkspaces).filter((thread) => threadWorkspace(thread));
    if (threads.length) invoke("slack_follow_threads", { threads }).catch(() => {});
  }

  // New replies in a thread with a workspace go to its agent, as a note to
  // read them and never as their text, once it is free (F56-5).
  const FORWARD_CHECK_MS = 10_000;
  let forwarding = false;

  async function forwardReplies() {
    if (forwarding) return;
    forwarding = true;
    try {
      const byThread = new Map<string, SlackFound[]>();
      for (const found of slackFound) {
        const thread = threadOf(found);
        const made = threadWorkspaces[thread];
        if (!made?.terminal || found.at <= made.at || aideSent[itemKey({ ...found, source: "slack" })]) continue;
        byThread.set(thread, [...(byThread.get(thread) ?? []), found]);
      }
      for (const [thread, replies] of byThread) {
        const made = threadWorkspace(thread);
        const target = made && agentTargets().find((each) => each.key === made.terminal);
        // A closed tab is not opened again, and a busy agent is not interrupted.
        if (!target || sendBlock(target, undefined)) continue;
        const id = await attachedTab(target);
        const handle = id === null ? undefined : panes.get(id)?.handle;
        if (!handle) continue;
        const text = forwardNote(replies);
        handle.paste(text);
        setTimeout(() => handle.write("\r"), 80);
        typedSinceIdle.delete(target.key);
        const at = Date.now();
        const sent = { ...aideSent };
        for (const reply of replies) sent[itemKey({ ...reply, source: "slack" })] = { label: target.label, key: target.key, at, text };
        aideSent = sent;
        keepJson(SENT_KEY, aideSent);
      }
    } finally {
      forwarding = false;
    }
  }

  // Looked at as replies come, and now and then for agents that were busy.
  $effect(() => {
    void slackFound.length;
    untrack(() => forwardReplies());
  });

  $effect(() => {
    const timer = setInterval(forwardReplies, FORWARD_CHECK_MS);
    return () => clearInterval(timer);
  });

  // Once the workspaces are known, their threads are followed.
  $effect(() => {
    if (entries.length) untrack(followThreads);
  });

  /** The repositories a workspace can be made from: the workspaces' own, and those beside them. */
  async function loadRepoChoices(): Promise<string[]> {
    const sources = [...new Set(entries.flatMap((entry) => entry.workspace.repos.map((repo) => repo.source)))];
    const parents = [...new Set(sources.map((source) => source.replace(/\/[^/]+\/?$/, "")))];
    const found = new Map<string, string>(sources.map((source) => [source, source.split("/").pop() ?? source]));
    for (const parent of parents) {
      for (const each of await listDirectory(parent).catch(() => [])) if (each.kind === "repository") found.set(each.path, each.name);
    }
    repoChoices = [...found].map(([path, name]) => ({ name, path })).sort((a, b) => a.name.localeCompare(b.name));
    return sources;
  }

  /** A name no workspace has: `name`, else with -2, -3 after it. */
  function freeName(name: string): string {
    const taken = new Set(entries.map((entry) => entry.name));
    if (!taken.has(name)) return name;
    let n = 2;
    while (taken.has(`${name}-${n}`)) n++;
    return `${name}-${n}`;
  }

  /** W: the thread's workspace's agent if it has one, else its proposal, made if not yet. */
  function proposeWorkspace(item: SlackFound) {
    const thread = threadOf(item);
    const made = threadWorkspace(thread);
    if (made) {
      startSend();
      if (sending) {
        const index = targetsFor({ ...item, source: "slack" }).findIndex((target) => target.key === made.terminal);
        if (index >= 0) sending.target = index;
      }
      noteCopy(`This thread's workspace is ${made.entry.name}`, "", true);
      return;
    }
    endSend();
    endComment(false);
    workspaceBox = thread;
    workspaceError = "";
    if (!workspaceDrafts[thread] && !proposing[thread]?.working) runProposal(item, thread);
    // At the preview's end, which may be out of view: brought into it at once.
    focusWorkspaceBox();
  }

  function focusWorkspaceBox() {
    tick().then(() => {
      document.querySelector<HTMLElement>(".aide-workspace input, .aide-workspace textarea")?.focus({ preventScroll: true });
      const preview = document.querySelector(".aide-preview");
      preview?.scrollTo({ top: preview.scrollHeight });
    });
  }

  /** Asks Claude Code for a proposal; it goes on while other items are looked at. */
  async function runProposal(item: SlackFound, thread: string) {
    proposing[thread] = { working: true };
    workspaceError = "";
    try {
      const sources = await loadRepoChoices();
      const made = await invoke<{ name: string; repos: string[]; why: string; instruction: string }>("slack_propose_workspace", { channel: item.channel, ts: item.ts, sources });
      const name = freeName(made.name || "slack-thread");
      const notes = name === made.name || !made.name ? [] : [`Named ${name}: ${made.name} exists.`];
      workspaceDrafts[thread] = { name, branch: name, repos: made.repos, instruction: made.instruction, why: made.why, notes };
      proposing[thread] = { working: false };
    } catch (error) {
      proposing[thread] = { working: false, error: String(error) };
      // Filled in by hand.
      workspaceDrafts[thread] ??= { name: "", branch: "", repos: [], instruction: "", why: "", notes: [] };
    }
    if (workspaceBox === thread) focusWorkspaceBox();
  }

  /** Closes the box; what it holds stays for the thread. */
  function endWorkspaceBox() {
    workspaceBox = null;
    workspaceError = "";
  }

  /** Makes the workspace, opens its agent behind Aide and sends it the item and the instruction (F56-3). */
  async function createAndSend(item: SlackFound) {
    const thread = threadOf(item);
    const draft = workspaceDrafts[thread];
    // Once started it goes on alone; after a failure to create it can start again.
    if (!draft || (workspaceStep?.thread === thread && !(workspaceStep.phase === 0 && workspaceStep.error))) return;
    const name = draft.name.trim();
    const branch = draft.branch.trim();
    if (!draft.repos.length) return void (workspaceError = "Choose at least one repository.");
    if (!draft.instruction.trim()) return void (workspaceError = "Write what the agent should do.");
    // The fields become text at once: it shows it started, and nothing
    // approved changes from here.
    workspaceError = "";
    instructionOpen = false;
    workspaceStep = { thread, phase: 0 };
    focusWorkspaceSteps();
    const problem = (await workspaceNameProblem(name).catch((error) => String(error))) ?? (await branchProblem(draft.repos, branch).catch((error) => String(error)));
    if (problem) return createFailed(thread, problem);
    try {
      await createWorkspace(name, draft.repos, branch);
    } catch (error) {
      return createFailed(thread, `Couldn't create the workspace: ${String(error).replace(/\.$/, "")}.`);
    }
    await refresh();
    const entry = entries.find((candidate) => candidate.name === name);
    if (!entry) return void (workspaceStep = { thread, phase: 1, error: "The workspace was made but could not be found." });
    const repos = draft.repos.map((path) => path.split("/").pop() ?? path);
    // Kept at once, so the thread's other messages go to it from now on.
    keepThreadWorkspace(thread, { workspace: name, terminal: "", at: Date.now(), repos, branch });
    workspaceStep = { thread, phase: 1 };
    await agentsLoaded;
    // Its session is named as the workspace, as /resume lists it.
    const id = await openTab(entry, agents[0], undefined, undefined, undefined, { name: agents[0].name, title: name });
    const terminal = tabsByEntry[entry.key]?.tabs.find((candidate) => candidate.id === id)?.terminal;
    if (!terminal) return void (workspaceStep = { thread, phase: 1, error: "Its tab could not be opened." });
    keepThreadWorkspace(thread, { workspace: name, terminal, at: Date.now(), repos, branch });
    await sendToNew(item, thread, entry, id, terminal);
  }

  /** Back to the fields, with the one at fault in focus. */
  function createFailed(thread: string, why: string) {
    workspaceStep = { thread, phase: 0, error: why };
    tick().then(() => {
      const field = /branch/i.test(why) ? ".aide-workspace input.mono" : ".aide-workspace input";
      document.querySelector<HTMLElement>(field)?.focus({ preventScroll: true });
    });
  }

  /** Brings the steps into view, the focus on the box so esc reaches it. */
  function focusWorkspaceSteps() {
    tick().then(() => {
      const box = document.querySelector<HTMLElement>(".aide-workspace");
      box?.focus({ preventScroll: true });
      box?.scrollIntoView({ block: "nearest" });
    });
  }

  /** Sends the item to the new workspace's agent once it has started, or says it did not. */
  async function sendToNew(item: SlackFound, thread: string, entry: Entry, id: number, terminal: string) {
    workspaceStep = { thread, phase: 1 };
    let waited = 0;
    for (; waited < AGENT_READY_MS && (panes.get(id)?.shell === undefined || !lastAgentEvent.has(terminal)); waited += 200) await new Promise((wake) => setTimeout(wake, 200));
    const handle = panes.get(id)?.handle;
    if (!handle || waited >= AGENT_READY_MS) {
      workspaceStep = { thread, phase: 2, error: "Claude Code didn't get ready in 30 seconds; nothing was sent." };
      tick().then(() => document.querySelector<HTMLElement>(".aide-workspace textarea")?.focus({ preventScroll: true }));
      return;
    }
    workspaceStep = { thread, phase: 2 };
    const label = `${entry.name} · ${tabLabel(tabsByEntry[entry.key]!.tabs.find((tab) => tab.id === id)!)}`;
    const key = itemKey({ ...item, source: "slack" });
    const text = agentPrompt({ ...item, source: "slack" }, workspaceDrafts[thread]?.instruction ?? "", slackContexts[key]?.context);
    handle.paste(text);
    setTimeout(() => handle.write("\r"), 80);
    aideSent = { ...aideSent, [key]: { label, key: terminal, at: Date.now(), text } };
    keepJson(SENT_KEY, aideSent);
    workspaceStep = null;
    delete workspaceDrafts[thread];
    if (workspaceBox === thread) endWorkspaceBox();
  }

  /** Sends again after the agent did not start in time. */
  function sendAgain(item: SlackFound) {
    const thread = threadOf(item);
    const made = threadWorkspace(thread);
    const id = made && tabsByEntry[made.entry.key]?.tabs.find((tab) => tab.terminal === made.terminal)?.id;
    if (made && typeof id === "number") sendToNew(item, thread, made.entry, id, made.terminal);
  }

  /** Goes to the tab an item was sent to. */
  async function goToSent(key: string) {
    const found = tabByKey(key);
    if (!found) return;
    leaveAide();
    if (found.entry.key !== selected) await select(found.entry);
    const tab = tabsByEntry[found.entry.key]?.tabs.find((candidate) => candidate.terminal === key);
    if (tab) activateTab(tab.id);
  }

  /** Keeps the comment written, or with `save` false lets it go. */
  function endComment(save: boolean) {
    if (commenting && save) aideComments = withComment(aideComments, commenting.key, commenting.text);
    commenting = null;
  }
  /** When the view was last left, in milliseconds: what came after is new. */
  let aideSeen = $state(readAideSeen());
  // Slack messages kept (F50-11): the newest read at once, then pushed as they come.
  let slackFound = $state<SlackFound[]>([]);
  // What Aide shows past what is read at once, loaded a page at a time as
  // the list nears its end: kept notifications and older Slack messages.
  const HISTORY_PAGE = 50;
  let olderNotices = $state<Notice[]>([]);
  let olderSlack = $state<SlackFound[]>([]);
  let historyEnd = $state({ notices: false, slack: false });
  let historyLoading = false;
  const aideFeed = $derived(feed([...notices, ...olderNotices], [...slackFound, ...olderSlack]));
  // Messages the user dealt with or looked at (F50-10), by item; an agent's
  // report keeps its own state in the notifications' history.
  const SLACK_RESOLVED_KEY = "quas.aideSlackResolved";
  const SLACK_SEEN_KEY = "quas.aideSlackSeen";
  let slackResolved = $state<string[]>(readKeys(SLACK_RESOLVED_KEY));
  let slackSeen = $state<string[]>(readKeys(SLACK_SEEN_KEY));
  const aideSections = $derived(sections(aideFeed, new Set(slackResolved), new Set(slackSeen)));

  function readKeys(key: string): string[] {
    try {
      const value = JSON.parse(store.getItem(key) ?? "[]");
      return Array.isArray(value) ? value.filter((each) => typeof each === "string").slice(-2000) : [];
    } catch {
      return [];
    }
  }

  $effect(() => {
    const resolved = JSON.stringify(slackResolved.slice(-2000));
    const seen = JSON.stringify(slackSeen.slice(-2000));
    try {
      store.setItem(SLACK_RESOLVED_KEY, resolved);
      store.setItem(SLACK_SEEN_KEY, seen);
    } catch {
      // Still shown; only not kept.
    }
  });

  // Slack's connection (F50-11), for trouble lines; healthy, it shows nothing.
  type SlackStatus = { configured: boolean; connected: boolean; reason: string | null; error: string | null; class: string | null; since: number | null; events_off: boolean };
  let slackStatus = $state<SlackStatus | null>(null);
  /** A self-mending loss shows after a minute; one of unknown cause is treated as needing the user after ten. */
  const SLACK_GRACE_MS = 60_000;
  const SLACK_ESCALATE_MS = 10 * 60_000;
  const slackTrouble = $derived.by((): { kind: "healing" | "user"; text: string; title: string; inSlack?: boolean } | null => {
    const state = slackStatus;
    // Connected, but Slack has turned the app's events off: fixed in Slack.
    if (state?.configured && state.connected && state.events_off) {
      return { kind: "user", text: "Slack stopped: events off", title: "Turn on Enable Events under your app's Event Subscriptions. Until then, messages come a few minutes late.", inSlack: true };
    }
    if (!state?.configured || state.connected || !state.error) return null;
    const down = state.since ? now - state.since * 1000 : 0;
    const needsUser = state.class === "user" || (state.class === "other" && down >= SLACK_ESCALATE_MS);
    if (needsUser) return { kind: "user", text: `Slack stopped: ${state.reason ?? "error"}`, title: state.error };
    if (down < SLACK_GRACE_MS) return null;
    const since = state.since ? new Date(state.since * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false }) : "";
    return { kind: "healing", text: `Slack reconnecting…${since ? ` since ${since}` : ""}`, title: state.error };
  });
  // Until Slack is connected or Settings has been opened once, Aide says
  // Slack can show there too; one who used the old Claude reading is told
  // it has stopped (F50-12).
  const SETTINGS_SEEN_KEY = "quas.settingsSeen";
  function openSlackApps() {
    invoke("open_link", { url: SLACK_APP_LIST_URL }).catch(() => {});
  }
  let settingsSeen = $state(readSettingsSeen());
  let polledBefore = $state(false);
  const slackInvite = $derived(
    slackStatus && !slackStatus.configured && !settingsSeen
      ? polledBefore
        ? "Slack is no longer read by Claude"
        : "Slack can show here too"
      : null,
  );

  function readSettingsSeen(): boolean {
    try {
      return store.getItem(SETTINGS_SEEN_KEY) === "1";
    } catch {
      return false;
    }
  }

  /** Reads the newest Slack messages kept. */
  async function readSlack() {
    slackFound = await invoke<SlackFound[]>("aide_slack").catch(() => slackFound);
  }
  /** Earlier rows by day, each with its index among all rows. */
  const earlierDays = $derived.by(() => {
    const base = aideSections.needsYou.length + aideSections.toReview.length;
    const days: { label: string; rows: { row: Row; index: number }[] }[] = [];
    aideSections.earlier.forEach((row, offset) => {
      const label = dayLabel(row.item.at, now);
      if (days.at(-1)?.label !== label) days.push({ label, rows: [] });
      days.at(-1)!.rows.push({ row, index: base + offset });
    });
    return days;
  });

  /** Every row in the order shown, for the keyboard: needs you, to review, earlier. */
  const aideRows = $derived([...aideSections.needsYou, ...aideSections.toReview, ...aideSections.earlier]);
  const focusedRow = $derived(aideRows[Math.min(aideFocus, aideRows.length - 1)] as Row | undefined);

  /** Marks the highlighted row dealt with, or with `resolved` false not, keeping the highlight's place (F50-10). */
  function resolveRow(resolved: boolean) {
    const row = focusedRow;
    if (!row) return;
    if (row.item.source === "slack") {
      slackResolved = resolved ? [...slackResolved.filter((key) => key !== row.key), row.key] : slackResolved.filter((key) => key !== row.key);
      return;
    }
    for (const item of [row.item, ...row.older]) if (item.source === "agent") notices = resolveNotice(notices, item, resolved);
  }

  // A message shown in the preview has been seen (F50-10).
  $effect(() => {
    const row = focusedRow;
    if (aideShown && !settingsShown && row?.item.source === "slack" && !slackSeen.includes(row.key)) slackSeen = [...slackSeen, row.key];
  });

  /** Moves the highlight to the next section's first row, or with `step` -1 the previous one's. */
  function jumpSection(step: number) {
    const starts = [0, aideSections.needsYou.length, aideSections.needsYou.length + aideSections.toReview.length].filter(
      (start, index, all) => start < aideRows.length && all.indexOf(start) === index,
    );
    const current = starts.filter((start) => start <= aideFocus).length - 1;
    aideFocus = starts[Math.min(Math.max(current + step, 0), starts.length - 1)] ?? 0;
  }

  /** Hands notifications leaving the page's store to the kept history (F50-4). */
  function keepHistory(left: Notice[]) {
    if (left.length) invoke("history_keep", { notices: left }).catch(() => {});
  }

  /** Loads the next page of history, if there is more and none is loading. */
  async function loadOlder() {
    if (historyLoading || (historyEnd.notices && historyEnd.slack)) return;
    historyLoading = true;
    try {
      const [kept, slack] = await invoke<[unknown[], SlackFound[]]>("history_page", {
        notices: historyEnd.notices ? Number.MAX_SAFE_INTEGER : olderNotices.length,
        slack: historyEnd.slack ? Number.MAX_SAFE_INTEGER : slackFound.length + olderSlack.length,
        limit: HISTORY_PAGE,
      });
      olderNotices = [...olderNotices, ...readNotices(kept)];
      olderSlack = [...olderSlack, ...slack];
      historyEnd = { notices: historyEnd.notices || kept.length < HISTORY_PAGE, slack: historyEnd.slack || slack.length < HISTORY_PAGE };
    } catch {
      historyEnd = { notices: true, slack: true };
    } finally {
      historyLoading = false;
    }
  }

  /** Loads more when the list is scrolled, or the highlight moved, near its end. */
  function nearEnd() {
    const list = document.querySelector(".aide");
    const scrolled = list ? list.scrollTop + list.clientHeight > list.scrollHeight - 240 : false;
    if (scrolled || aideFocus >= aideRows.length - 5) loadOlder();
  }
  /** What the sidebar counts: what needs the user (F50-1). */
  const aideNew = $derived(aideSections.needsYou.length);
  /** Done work not looked at yet, a quieter mark beside the count (F50-1). */
  const aideReview = $derived(aideSections.toReview.length);
  /** Both marks in words, for pointing at them. */
  const aideMarks = $derived([aideNew ? `${aideNew} need you` : "", aideReview ? `${aideReview} done to review` : ""].filter(Boolean).join(" · "));


  function readAideSeen(): number {
    try {
      return Number(store.getItem(AIDE_SEEN_KEY)) || 0;
    } catch {
      return 0;
    }
  }

  /** Shows Aide in place of the workspace, or, shown, goes back to it. */
  function toggleAide() {
    if (aideShown) {
      leaveAide();
      show();
      return;
    }
    sidebarFocus = null;
    aideShown = true;
    aideFocus = 0;
    // History loads afresh each time, from the newest.
    olderNotices = [];
    olderSlack = [];
    historyEnd = { notices: false, slack: false };
    readSlack().then(() => tick()).then(nearEnd);
    (document.activeElement as HTMLElement | null)?.blur();
  }

  /** Leaves the view; what it showed is no longer new. */
  function leaveAide() {
    if (!aideShown) return;
    aideShown = false;
    commenting = null;
    if (copyHints) endCopyHints();
    aideSeen = Date.now();
    try {
      store.setItem(AIDE_SEEN_KEY, String(aideSeen));
    } catch {
      // Only not remembered.
    }
  }

  /** How many items a page of the feed holds, as shown. */
  function aidePageSize(): number {
    const feedBox = document.querySelector(".aide")?.getBoundingClientRect();
    const item = document.querySelector(".aide-row")?.getBoundingClientRect();
    return feedBox && item?.height ? Math.max(1, Math.floor(feedBox.height / item.height) - 1) : 5;
  }

  /** When the ⇧↑ or ⇧↓ now scrolling the preview was pressed, for its speeding up (F50-3). */
  let previewHeldSince = 0;
  /** A line of the preview, in pixels, as its keys count them. */
  const PREVIEW_LINE = 20;
  /** The most lines one key repeat scrolls the preview. */
  const MOST_PREVIEW_LINES = 10;

  /** The view's keys, wherever the focus is: ↑ ↓ move, fn↑ fn↓ or ⌥⇧↑ ⌥⇧↓ a page, ↵ opens, R gathers now, esc goes back. */
  function onAideKey(event: KeyboardEvent): boolean {
    // Writing a comment: ⌘↵ keeps it, esc lets it go, other keys type.
    // Writing what to send: ⌘↵ sends, ⇧⌘↵ sends and marks it done, Tab
    // moves between the targets and the box, ↑↓ pick a target, esc closes.
    if (sending && (event.target === sendInput || (event.target as Element | null)?.closest?.(".aide-send"))) {
      if (event.isComposing) return false;
      const item = focusedRow?.item;
      const count = item ? targetsFor(item).length : 0;
      if (event.key === "Enter" && event.metaKey) send(event.shiftKey);
      else if (event.key === "Escape") {
        endSend();
        (document.activeElement as HTMLElement | null)?.blur();
      } else if (event.key === "Tab" && item?.source === "slack") {
        sending.onList = !sending.onList;
        if (!sending.onList) sendInput?.focus();
        else (document.activeElement as HTMLElement | null)?.blur(), document.querySelector<HTMLElement>(".aide-send")?.focus();
      } else if (event.key === "Tab") {
        // The box is the only stop.
      } else if (sending.onList && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
        sending.target = Math.min(Math.max(sending.target + (event.key === "ArrowDown" ? 1 : -1), 0), Math.max(count - 1, 0));
        sendError = "";
      } else return false;
      event.preventDefault();
      event.stopPropagation();
      return true;
    }
    // The workspace box: ⌘↵ makes and sends, ⌘R proposes again, esc
    // closes, Tab goes round its fields, other keys type (F56-2).
    if (workspaceBox && (event.target as Element | null)?.closest?.(".aide-workspace")) {
      if (event.isComposing) return false;
      const item = focusedRow?.item;
      const step = workspaceStep?.thread === workspaceBox ? workspaceStep : null;
      if (event.key === "Enter" && event.metaKey && item?.source === "slack") {
        if (step?.phase === 2 && step.error) sendAgain(item);
        else createAndSend(item);
      } else if (event.metaKey && event.code === "KeyR" && item?.source === "slack") {
        if (!step) runProposal(item, workspaceBox);
      }
      else if (event.key === "Escape") {
        endWorkspaceBox();
        (document.activeElement as HTMLElement | null)?.blur();
      } else if (event.key === "Tab") {
        const fields = [...document.querySelectorAll<HTMLElement>(".aide-workspace input, .aide-workspace textarea")];
        const at = fields.indexOf(event.target as HTMLElement);
        fields[(at + (event.shiftKey ? -1 : 1) + fields.length) % fields.length]?.focus();
      } else return false;
      event.preventDefault();
      event.stopPropagation();
      return true;
    }
    if (commenting && event.target === commentInput) {
      if (event.isComposing) return false;
      if (event.key === "Enter" && event.metaKey) endComment(true);
      else if (event.key === "Escape") endComment(false);
      else return false;
      event.preventDefault();
      event.stopPropagation();
      return true;
    }
    // Labeled: a label's key copies, Y and esc leave, ↑↓ leave and move,
    // ⇧↑↓ scroll, and other keys do nothing (F55).
    if (copyHints) {
      if (event.metaKey || event.ctrlKey || event.altKey) return false;
      const scrolls = event.shiftKey && ["ArrowUp", "ArrowDown", "PageUp", "PageDown"].includes(event.key);
      if (!scrolls) {
        const moves = event.key === "ArrowUp" || event.key === "ArrowDown";
        const label = event.shiftKey ? null : hintLabel(event.code);
        const hint = label ? copyHints.find((each) => each.label === label) : undefined;
        if (hint) copyValue(hint.value, hint.kind, hint.element);
        if (hint || moves || event.key === "Escape" || event.code === "KeyY") endCopyHints();
        if (!moves) {
          event.preventDefault();
          event.stopPropagation();
          return true;
        }
      }
    }
    // ⌥↑ ⌥↓ go to the next or previous section (F50-10).
    if (event.altKey && !event.shiftKey && !event.metaKey && !event.ctrlKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      jumpSection(event.key === "ArrowDown" ? 1 : -1);
      event.preventDefault();
      event.stopPropagation();
      tick().then(() => document.querySelector(".aide-row.highlighted")?.scrollIntoView({ block: "nearest" }));
      return true;
    }
    // ⌥⇧↑ ⌥⇧↓ move a page, as fn↑ fn↓ do and as they page a tab (F44-2, F50-3).
    const pages = event.altKey ? pageScrollStep(event) : 0;
    if (!pages && (event.metaKey || event.ctrlKey || event.altKey)) return false;
    const key = pages ? (pages < 0 ? "PageUp" : "PageDown") : event.key;
    // ⇧↑ ⇧↓ scroll the preview a few lines, ⇧fn↑ ⇧fn↓ a page, as in a terminal (F44).
    const preview = document.querySelector(".aide-preview");
    if (!pages && event.shiftKey && preview && ["ArrowUp", "ArrowDown", "PageUp", "PageDown"].includes(event.key)) {
      const page = event.key.startsWith("Page");
      // Held down, ⇧↑ ⇧↓ speed up from where the press began, as in a tab (F44-5).
      if (!event.repeat) previewHeldSince = event.timeStamp;
      const lines = Math.min(linesPerRepeat(event.timeStamp - previewHeldSince) + 2, MOST_PREVIEW_LINES);
      const step = page ? preview.clientHeight * 0.9 : lines * PREVIEW_LINE;
      preview.scrollBy({ top: event.key.endsWith("Up") ? -step : step });
      event.preventDefault();
      event.stopPropagation();
      return true;
    }
    const last = aideRows.length - 1;
    // Moving to another item lets a comment being written go.
    if (commenting && (key.startsWith("Arrow") || key.startsWith("Page") || key === "Home" || key === "End")) endComment(false);
    if (key === "ArrowUp") aideFocus = Math.max(Math.min(aideFocus, last) - 1, 0);
    else if (key === "ArrowDown") aideFocus = Math.min(aideFocus + 1, Math.max(last, 0));
    else if (key === "PageUp") aideFocus = Math.max(Math.min(aideFocus, last) - aidePageSize(), 0);
    else if (key === "PageDown") aideFocus = Math.min(aideFocus + aidePageSize(), Math.max(last, 0));
    else if (key === "Home") {
      aideFocus = 0;
      document.querySelector(".aide")?.scrollTo({ top: 0 });
    }
    else if (key === "End") aideFocus = Math.max(last, 0);
    else if (event.key === "Enter" && focusedRow) openAideItem(focusedRow.item);
    // By the physical key, so they work in any input source, Korean included.
    else if (event.code === "KeyC" && !event.shiftKey) startComment();
    else if (event.code === "KeyA" && !event.shiftKey) startSend();
    else if (event.code === "KeyE" && !event.shiftKey) resolveRow(true);
    else if (event.code === "KeyS" && !event.shiftKey && focusedRow?.item.source === "slack" && shownContext(focusedRow.item)) summarize(focusedRow.item);
    else if (event.code === "KeyT" && !event.shiftKey && focusedRow?.item.source === "slack" && foldsThread(focusedRow.item)) toggleThread(focusedRow.key);
    else if (event.code === "KeyU" && !event.shiftKey) resolveRow(false);
    else if (event.code === "KeyY" && !event.shiftKey && focusedRow) startCopyHints();
    else if (event.code === "KeyW" && !event.shiftKey && focusedRow?.item.source === "slack") proposeWorkspace(focusedRow.item);
    else if (event.key === "Escape") toggleAide();
    // Tab moves the focus nowhere in the view.
    else if (event.key !== "Tab") return false;
    event.preventDefault();
    event.stopPropagation();
    if (key.startsWith("Arrow") || key.startsWith("Page") || key === "Home" || key === "End") {
      tick().then(() => document.querySelector(".aide-row.highlighted")?.scrollIntoView({ block: "nearest" }));
      nearEnd();
    }
    return true;
  }

  /** Goes to what an item is about: an agent's tab, or a message's link in the browser. */
  function openAideItem(item: FeedItem) {
    if (item.source === "slack") {
      if (item.link) invoke("open_link", { url: item.link }).catch(() => {});
      return;
    }
    const entry = entries.find((candidate) => candidate.cwd === item.workspace);
    if (!entry) return;
    // A report is a notification: going to it reads its tab's (F47-5).
    openNotice(entry, item);
  }

  // What an item names, copied whole (F55): on Y each gets a label, and
  // its key copies it; what was copied shows at the key bar's end.
  type CopyHint = { label: string; value: string; kind: string; element: Element };
  let copyHints = $state<CopyHint[] | null>(null);
  let copyHintsFor = "";
  // What was copied, as what it is and its value.
  let copyNote = $state<{ what: string; value: string; dim: boolean } | null>(null);
  let copyNoteTimer: ReturnType<typeof setTimeout> | undefined;

  function noteCopy(what: string, value = "", dim = false) {
    clearTimeout(copyNoteTimer);
    copyNote = { what, value, dim };
    copyNoteTimer = setTimeout(() => (copyNote = null), 2000);
  }

  /** Copies `value`, a `kind`, flashing `element`, what shows it. */
  function copyValue(value: string, kind: string, element?: Element | null) {
    invoke("clipboard_write", { text: value }).then(() => {
      noteCopy(kind, middleCut(value));
      if (!element) return;
      element.classList.remove("copy-flash");
      void (element as HTMLElement).offsetWidth;
      element.classList.add("copy-flash");
      setTimeout(() => element.classList.remove("copy-flash"), 600);
    }, showError);
  }

  /** Labels what the preview shows can be copied, each once, where it first shows. */
  async function startCopyHints() {
    copyHintsFor = focusedRow?.key ?? "";
    // Shows the item's path, branch or link, which are labeled first.
    copyHints = [];
    await tick();
    const seen = new Set<string>();
    const hints: CopyHint[] = [];
    for (const element of document.querySelectorAll(".aide-preview [data-copy]")) {
      const value = element.getAttribute("data-copy") ?? "";
      if (!value || seen.has(value) || hints.length >= HINT_LABELS.length) continue;
      seen.add(value);
      const label = HINT_LABELS[hints.length];
      hints.push({ label, value, kind: element.getAttribute("data-kind") ?? "", element });
    }
    if (hints.length > 1) {
      for (const hint of hints) hint.element.setAttribute("data-hint", hint.label);
      copyHints = hints;
      return;
    }
    copyHints = null;
    // One is copied at once.
    if (hints.length) copyValue(hints[0].value, hints[0].kind);
    else noteCopy("Nothing to copy in this item.", "", true);
  }

  function endCopyHints() {
    for (const element of document.querySelectorAll(".aide-preview [data-hint]")) element.removeAttribute("data-hint");
    copyHints = null;
  }

  // Another item ends them.
  $effect(() => {
    const key = focusedRow?.key ?? "";
    untrack(() => {
      if (copyHints && key !== copyHintsFor) endCopyHints();
    });
  });

  // The workspace box is the thread's: another thread's item closes it.
  $effect(() => {
    const item = focusedRow?.item;
    untrack(() => {
      if (workspaceBox && (item?.source !== "slack" || threadOf(item) !== workspaceBox)) endWorkspaceBox();
    });
  });

  /** A workspace's branches, each once. */
  function branchesOf(cwd: string): string[] {
    return [...new Set(entries.find((entry) => entry.cwd === cwd)?.workspace.repos.map((repo) => repo.branch) ?? [])];
  }

  /** A link's menu in the preview: open it or copy it. */
  function previewMenu(event: MouseEvent) {
    const link = (event.target as Element).closest(".aide-preview a[href]");
    if (!link) return;
    const href = link.getAttribute("href") ?? "";
    popupMenu(event, [
      { text: "Open Link", action: () => invoke("open_link", { url: href }).catch(() => {}) },
      { text: "Copy Link", action: () => copyValue(href, link.getAttribute("data-kind") ?? "link", link) },
    ]);
  }

  /** An agent's report whole, else its first line. */
  function agentText(item: AgentItem): string {
    return item.text ?? item.detail ?? (item.kind === "input" ? "Needs input" : "Done");
  }

  /** A link clicked in the preview opens in the browser, not in place of Quas. */
  function openPreviewLink(event: MouseEvent) {
    // What is found copies on a click, links only while labeled (F55);
    // a click that ends selecting text leaves it to ⌘C.
    const found = (event.target as Element).closest("[data-copy]");
    if (found && (copyHints || !found.hasAttribute("data-url")) && !window.getSelection()?.toString()) {
      event.preventDefault();
      copyValue(found.getAttribute("data-copy") ?? "", found.getAttribute("data-kind") ?? "", found);
      if (copyHints) endCopyHints();
      return;
    }
    const link = (event.target as Element).closest("a[href]");
    if (!link) return;
    event.preventDefault();
    invoke("open_link", { url: link.getAttribute("href") }).catch(() => {});
  }

  /** When an item came, as a clock time today or a date before. */
  function aideTime(at: number): string {
    const date = new Date(at);
    const today = new Date(now).toDateString() === date.toDateString();
    return today ? date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : date.toLocaleDateString([], { month: "numeric", day: "numeric" });
  }

  /** Notifies for what the agent of the tab running under `key` reported, opened or not (F47-1, F49-1). */
  function onAgentActivity(key: string, event: string, detail?: string | null, text?: string | null) {
    const activity = hookActivity(event);
    const found = tabByKey(key);
    if (!activity || !found?.agent) return;
    const { entry } = found;
    if (activity === "working") {
      notices = resolveTab(markRead(notices, key), key);
      return;
    }
    const notice: Notice = { workspace: entry.cwd, terminal: key, tab: found.name, kind: activity, at: Date.now(), read: false };
    if (detail) notice.detail = detail;
    if (text) notice.text = text;
    // Kept even for the tab being looked at, which reads it at once (F47-2).
    const [next, left] = notifyLeaving(notices, notice);
    notices = next;
    keepHistory(left);
    // While Quas is in the back, Notification Center shows it too (F47-8).
    if (!windowFocused) {
      const title = `${entry.name} · ${notice.tab}`;
      const subtitle = activity === "input" ? "Needs input" : "Done";
      invoke("notice_show", { title, subtitle, message: detail ?? "", terminal: key }).catch(() => {});
    }
  }

  /** Gives the sidebar keyboard focus, showing it if hidden (F39-1). */
  function focusSidebar() {
    if (entries.length === 0) return;
    // A zoomed tab hides the sidebar; zooming ends first (F28-4).
    zoomed = false;
    if (sidebarHidden) {
      sidebarHidden = false;
      try {
        store.setItem(SIDEBAR_KEY, "false");
      } catch {
        // Still shown; it is only not remembered.
      }
    }
    sidebarFocus = entryRow(selected);
    (document.activeElement as HTMLElement | null)?.blur();
  }

  /** Handles a key while the sidebar has focus; false lets a ⌘ shortcut through (F39-2–F39-4). */
  function onSidebarKey(event: KeyboardEvent): boolean {
    if (sidebarFocus === null) return false;
    if (event.isComposing) return true;
    if (event.key === "Escape" || isFocusSidebarShortcut(event)) {
      event.preventDefault();
      event.stopPropagation();
      focusActive();
      return true;
    }
    if (event.metaKey) {
      sidebarFocus = null;
      return false;
    }
    // ⌃Tab walks the tabs from here too; the tab reached takes the focus (F7-5).
    if (recentTabStep(event) !== 0) return false;
    event.preventDefault();
    event.stopPropagation();
    const last = sidebarRows.length - 1;
    const row = sidebarRows[Math.min(sidebarFocus, last)];
    // Aide, above the workspaces, is row AIDE_ROW.
    if (event.key === "ArrowUp") sidebarFocus = Math.min(Math.max(sidebarFocus - 1, AIDE_ROW), last);
    else if (event.key === "ArrowDown") sidebarFocus = Math.min(sidebarFocus + 1, last);
    else if (event.key === "Enter" && sidebarFocus === AIDE_ROW) toggleAide();
    else if (event.key === "Enter" && row?.notice) openNotice(row.entry, row.notice);
    else if (event.key === "Enter") select(row?.entry);
    else if (event.key === "Backspace" && row?.notice) dismissNotice(row.notice);
    return true;
  }

  // The sidebar's width, dragged at its edge and remembered like whether it
  // is hidden (F14).
  const SIDEBAR_WIDTH_KEY = "quas.sidebarWidth";
  const SIDEBAR_WIDTH = { default: 220, min: 160, max: 480, step: 20 };
  let sidebarWidth = $state(readSidebarWidth());

  function readSidebarWidth(): number {
    try {
      const stored = Number(store.getItem(SIDEBAR_WIDTH_KEY));
      return stored ? clampSidebarWidth(stored) : SIDEBAR_WIDTH.default;
    } catch {
      return SIDEBAR_WIDTH.default;
    }
  }

  function clampSidebarWidth(width: number): number {
    return Math.round(Math.min(Math.max(width, SIDEBAR_WIDTH.min), SIDEBAR_WIDTH.max));
  }

  function saveSidebarWidth(width: number) {
    sidebarWidth = clampSidebarWidth(width);
    try {
      store.setItem(SIDEBAR_WIDTH_KEY, String(sidebarWidth));
    } catch {
      // Still resized; it is only not remembered.
    }
  }

  /** Drags the sidebar's edge: the pointer is captured until it is released. */
  function startResize(event: PointerEvent) {
    if (event.button !== 0) return;
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    document.body.classList.add("resizing");
    handle.classList.add("dragging");
    // The sidebar is zoomed with the UI (F32), its width in unzoomed pixels.
    const move = (moved: PointerEvent) => (sidebarWidth = clampSidebarWidth(moved.clientX / uiScale));
    const end = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", end);
      handle.removeEventListener("pointercancel", end);
      document.body.classList.remove("resizing");
      handle.classList.remove("dragging");
      saveSidebarWidth(sidebarWidth);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", end);
    handle.addEventListener("pointercancel", end);
  }

  // The left tab group's share of the width when there are two (F27), each
  // workspace its own, by its directory, remembered like the sidebar's width.
  const GROUP_SPLITS_KEY = "quas.groupSplits";
  /** Where the one share for every workspace was kept before; it starts them all. */
  const OLD_GROUP_SPLIT_KEY = "quas.groupSplit";
  const GROUP_SPLIT = { even: 0.5, min: 0.2, max: 0.8, step: 0.05 };
  let groupSplits = $state<Record<string, number>>(readGroupSplits());
  const groupSplit = $derived((current && groupSplits[current.cwd]) || oldGroupSplit());
  let groupsElement = $state<HTMLDivElement>();

  function readGroupSplits(): Record<string, number> {
    try {
      const value = JSON.parse(store.getItem(GROUP_SPLITS_KEY) ?? "{}");
      if (typeof value !== "object" || value === null) return {};
      return Object.fromEntries(Object.entries(value).filter((entry): entry is [string, number] => typeof entry[1] === "number").map(([cwd, share]) => [cwd, clampGroupSplit(share)]));
    } catch {
      return {};
    }
  }

  /** The share a workspace starts with until set: the one kept for all before, else half and half. */
  function oldGroupSplit(): number {
    try {
      const stored = Number(store.getItem(OLD_GROUP_SPLIT_KEY));
      return stored ? clampGroupSplit(stored) : GROUP_SPLIT.even;
    } catch {
      return GROUP_SPLIT.even;
    }
  }

  function clampGroupSplit(share: number): number {
    // Rounded, so steps from half and half land on round shares again.
    return Math.round(Math.min(Math.max(share, GROUP_SPLIT.min), GROUP_SPLIT.max) * 1000) / 1000;
  }

  /** Sets the selected workspace's share, kept with the others' unless `keep` is false, as while dragging. */
  function saveGroupSplit(share: number, keep = true) {
    if (!current) return;
    groupSplits = { ...groupSplits, [current.cwd]: clampGroupSplit(share) };
    if (!keep) return;
    try {
      store.setItem(GROUP_SPLITS_KEY, JSON.stringify(groupSplits));
    } catch {
      // Still resized; it is only not remembered.
    }
  }

  /** Drags the line between the groups, as the sidebar's edge is dragged. */
  function startGroupResize(event: PointerEvent) {
    if (event.button !== 0 || !groupsElement) return;
    const handle = event.currentTarget as HTMLElement;
    const area = groupsElement.getBoundingClientRect();
    handle.setPointerCapture(event.pointerId);
    document.body.classList.add("resizing");
    handle.classList.add("dragging");
    const move = (moved: PointerEvent) => saveGroupSplit((moved.clientX - area.left) / area.width, false);
    const end = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", end);
      handle.removeEventListener("pointercancel", end);
      document.body.classList.remove("resizing");
      handle.classList.remove("dragging");
      saveGroupSplit(groupSplit);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", end);
    handle.addEventListener("pointercancel", end);
  }

  /** Whether the selected workspace has a right group, so the line between them exists. */
  const twoGroups = $derived(currentTabs?.tabs.some((tab) => tab.group === 1) ?? false);

  // The UI's size (F32): a zoom on the app's own parts, set as --ui-zoom on
  // the page, never on the terminals. Remembered like the sidebar's width.
  const UI_SCALE_KEY = "quas.uiScale";
  const UI_SCALE = { default: 1, min: 0.8, max: 1.6, step: 0.1 };
  let uiScale = $state(readUiScale());

  function readUiScale(): number {
    try {
      const stored = Number(store.getItem(UI_SCALE_KEY));
      return stored ? clampUiScale(stored) : UI_SCALE.default;
    } catch {
      return UI_SCALE.default;
    }
  }

  function clampUiScale(scale: number): number {
    return Math.round(Math.min(Math.max(scale, UI_SCALE.min), UI_SCALE.max) * 10) / 10;
  }

  function saveUiScale(scale: number) {
    uiScale = clampUiScale(scale);
    try {
      store.setItem(UI_SCALE_KEY, String(uiScale));
    } catch {
      // Still resized; it is only not remembered.
    }
  }

  $effect(() => {
    document.documentElement.style.setProperty("--ui-zoom", String(uiScale));
  });

  // Whether the key bar is hidden (F19), remembered like the sidebar.
  const KEYBAR_KEY = "quas.keyBarHidden";
  let keyBarHidden = $state(readFlag(KEYBAR_KEY));

  function readFlag(key: string): boolean {
    try {
      return store.getItem(key) === "true";
    } catch {
      return false;
    }
  }

  function toggleKeyBar() {
    keyBarHidden = !keyBarHidden;
    try {
      store.setItem(KEYBAR_KEY, String(keyBarHidden));
    } catch {
      // Still toggles; it is only not remembered.
    }
    focusActive();
  }

  /** The active tab's font size keys and the UI's, as the key bar lists them (F31-3, F32-4). */
  const FONT_SIZE_HINTS = [
    { keys: "⌘= ⌘- ⌘0", label: "Font size" },
    { keys: "⌥⌘= ⌥⌘- ⌥⌘0", label: "UI size" },
  ];

  /** Which key bar hints give way when it is narrow, lowest first (F19-2); the rest never do. */
  const HINT_DROP: Record<string, number> = {
    Page: 1,
    Scroll: 2,
    Hide: 3,
    Recent: 4,
    Zoom: 5,
    Move: 6,
    "Font size": 7,
    "UI size": 8,
    Split: 9,
  };

  /** The keys scrolling the active tab, as the key bar lists them (F44-6). */
  const SCROLL_HINTS = [
    { keys: "⇧↑↓", label: "Scroll" },
    { keys: "⌥⇧↑↓", label: "Page" },
  ];

  /** What the key bar lists (F19-1): the tab keys that do something right now. */
  const keyHints = $derived.by(() => {
    const tabs = currentTabs?.tabs.length ?? 0;
    // Zoomed, the keys that still work there, the way back last (F28-2).
    if (zoomed) {
      const hints: { keys: string; label: string }[] = [
        { keys: "⌘T", label: "New tab" },
        { keys: "⇧⌘R", label: "Rename" },
        { keys: "⌘W", label: "Close" },
      ];
      if (tabs > 1) hints.push({ keys: "⇧⌘[ ]", label: "Tabs" }, { keys: "⌃Tab", label: "Recent" });
      hints.push(...SCROLL_HINTS, ...FONT_SIZE_HINTS, { keys: "⌥⌘/", label: "Hide" }, { keys: "⇧⌘↵", label: "Restore" });
      return hints;
    }
    const hints: { keys: string; label: string }[] = [{ keys: "⌘T", label: "New tab" }];
    if (tabs > 0) hints.push({ keys: "⇧⌘R", label: "Rename" }, { keys: "⌘W", label: "Close" });
    if (tabs > 1) {
      hints.push({ keys: "⇧⌘[ ]", label: "Tabs" }, { keys: "⌃Tab", label: "Recent" });
      hints.push({ keys: "⇧⌘← →", label: "Move" });
    }
    if (twoGroups) hints.push({ keys: "⌥⌘[ ⌥⌘] ⌥⌘\\", label: "Split" });
    if (tabs > 0) hints.push(...SCROLL_HINTS, { keys: "⇧⌘↵", label: "Zoom" }, ...FONT_SIZE_HINTS);
    hints.push({ keys: "⌥⌘/", label: "Hide" });
    return hints;
  });

  /** Runs a View menu item (src-tauri/src/menu.rs), which owns the sidebar's, the groups' and the key bar's keys. */
  function onMenu(id: string) {
    if (dialog) return;
    if (id === "settings") return openSettings();
    // Over Settings only the UI's size changes; the rest is under it (F52-1).
    if (settingsShown && !id.startsWith("ui-")) return;
    // Aide's view shows no tab to zoom, size or split, nor the sidebar.
    if (aideShown && (id === "zoom-tab" || /^(text|split|sidebar|toggle-sidebar)/.test(id))) return;
    closeContextMenu();
    // Other shortcuts end the sidebar's focus first (F39-4), and the
    // keyboard goes back to the terminal.
    if (sidebarFocus !== null) {
      sidebarFocus = null;
      focusActive();
    }
    // The new tab menu sits where its button was; the layout may move it.
    tabMenu = null;
    const step = SIDEBAR_WIDTH.step;
    if (id.startsWith("split-")) {
      if (!twoGroups) return;
      if (id === "split-left") saveGroupSplit(groupSplit - GROUP_SPLIT.step);
      else if (id === "split-right") saveGroupSplit(groupSplit + GROUP_SPLIT.step);
      else if (id === "split-even") saveGroupSplit(GROUP_SPLIT.even);
      return;
    }
    if (id === "zoom-tab") return void toggleZoom();
    if (id === "ui-bigger") return saveUiScale(uiScale + UI_SCALE.step);
    if (id === "ui-smaller") return saveUiScale(uiScale - UI_SCALE.step);
    if (id === "ui-actual") return saveUiScale(UI_SCALE.default);
    if (id === "text-bigger") return changeFontSize(currentTabs?.active, 1);
    if (id === "text-smaller") return changeFontSize(currentTabs?.active, -1);
    if (id === "text-actual") return changeFontSize(currentTabs?.active, 0);
    if (id === "toggle-keybar") toggleKeyBar();
    else if (id === "toggle-sidebar") toggleSidebar();
    else if (sidebarHidden) return;
    else if (id === "sidebar-narrower") saveSidebarWidth(sidebarWidth - step);
    else if (id === "sidebar-wider") saveSidebarWidth(sidebarWidth + step);
    else if (id === "sidebar-default") saveSidebarWidth(SIDEBAR_WIDTH.default);
  }

  // Keep the shown tabs fully in view in their tab bars, however they were
  // selected: shortcuts can reach a tab scrolled out of sight (F15).
  $effect(() => {
    void currentTabs?.active;
    void currentTabs?.shown[0];
    void currentTabs?.shown[1];
    void currentTabs?.tabs.length;
    tick().then(() => {
      for (const tab of document.querySelectorAll(".tabbar .tab.shown")) {
        tab.scrollIntoView({ block: "nearest", inline: "nearest" });
      }
    });
  });

  // The new tab menu (F16): what a tab can run, numbered, below the "New
  // tab" button. While it is open it takes every key.
  let tabMenu = $state<{ highlighted: number; left: number; top: number; group: Group } | null>(null);
  const newTabButtons: HTMLButtonElement[] = $state([]);
  /**
   * What a new tab can run, as the new tab menu lists it: a terminal in each
   * of the workspace's repositories first, as they are used most, then one
   * in the workspace's directory, then each agent. `name` is what a new tab
   * of the kind is named after (F8).
   */
  type TabKind = { label: string; kind: string; name: string; agent?: Agent; cwd?: string; repo?: boolean };
  const tabKinds = $derived<TabKind[]>([
    ...(current?.workspace.repos ?? []).map((repo) => ({
      label: repo.name,
      kind: "terminal",
      name: repo.name,
      cwd: repo.path,
      repo: true,
    })),
    { label: "Workspace", kind: "terminal", name: "Terminal" },
    ...agents.map((agent) => ({ label: agent.name, kind: "agent", name: agent.name, agent })),
  ]);

  // One tab filling the window (F28): a mode of the window, so moving to
  // another tab shows it zoomed too. Not remembered across restarts.
  let zoomed = $state(false);

  async function toggleZoom() {
    // Renaming and the new tab menu need the whole layout (F28-4).
    if (renaming || tabMenu) return;
    if (!zoomed && !currentTabs?.tabs.length) return;
    zoomed = !zoomed;
    await tick();
    focusActive();
  }

  // Dialogs and closing tabs need the whole layout, and an empty workspace
  // has nothing to zoom (F28-4).
  $effect(() => {
    // A workspace whose tabs are still coming back is not empty.
    const empty = currentTabs !== undefined && currentTabs.tabs.length === 0 && !restoring.has(selected);
    if (zoomed && (dialog || empty)) zoomed = false;
  });

  /** Opens the menu below a group's + button: the focused group's for ⌘T. */
  async function openTabMenu(group: Group = focusedGroup) {
    // The same group's button closes its menu; the other group's moves it.
    if (tabMenu?.group === group) return closeTabMenu();
    // The button is placed only once the layout is back (F28-4).
    if (zoomed) {
      zoomed = false;
      await tick();
    }
    const button = newTabButtons[group];
    if (!current || !button) return;
    const place = button.getBoundingClientRect();
    tabMenu = { highlighted: 0, left: place.left, top: place.bottom + 4, group };
  }

  function closeTabMenu() {
    tabMenu = null;
    focusActive();
  }

  // Context menus (F29), drawn by the page (ADR 0015): an item has its
  // text, its key as F33 writes keys, and what it does.
  type MenuEntry = { text: string; key?: string; action: () => void } | "separator";

  /** The open context menu, where it is, and the highlighted item's index, if any. */
  let contextMenu = $state<{
    entries: MenuEntry[];
    left: number;
    top: number;
    highlighted: number | null;
    /** Opened with the sidebar focused (F39), which gets focus back on closing (F40-2). */
    sidebar: boolean;
  } | null>(null);
  let contextMenuElement = $state<HTMLElement | undefined>();

  /** Opens a menu at the pointer, inside the window (F29-6). */
  function popupMenu(event: MouseEvent, entries: MenuEntry[], sidebar = false) {
    event.preventDefault();
    event.stopPropagation();
    openMenu(entries, event.clientX, event.clientY, false, sidebar);
  }

  /** Opens a menu at (`left`, `top`), moved inside the window, with the first item highlighted if `first` (F40-2). */
  async function openMenu(entries: MenuEntry[], left: number, top: number, first: boolean, sidebar = false) {
    const highlighted = first ? entries.findIndex((entry) => entry !== "separator") : -1;
    contextMenu = { entries, left, top, highlighted: highlighted < 0 ? null : highlighted, sidebar };
    // Keys typed while it is open reach no terminal.
    (document.activeElement as HTMLElement | null)?.blur();
    await tick();
    if (!contextMenu || !contextMenuElement) return;
    const { width, height } = contextMenuElement.getBoundingClientRect();
    const margin = 4;
    contextMenu.left = Math.max(Math.min(contextMenu.left, innerWidth - width - margin), margin);
    contextMenu.top = Math.max(Math.min(contextMenu.top, innerHeight - height - margin), margin);
  }

  /**
   * ⇧F10: the menu of what has keyboard focus, the first item highlighted
   * (F40): the highlighted workspace's below its entry with the sidebar
   * focused, else the active terminal's at its text cursor. Again, it closes.
   */
  async function openMenuFromKeyboard() {
    if (contextMenu) return closeContextMenu();
    if (sidebarFocus !== null) {
      const entry = sidebarRows[sidebarFocus]?.entry;
      const place = document.querySelector(`nav [data-row="${sidebarFocus}"]`)?.getBoundingClientRect();
      if (!entry || !place) return;
      sidebarFocus = null;
      if (entry.key !== selected) await select(entry);
      return openMenu(await workspaceMenu(entry), place.left, place.bottom, true, true);
    }
    const id = currentTabs?.active;
    const pane = id != null ? panes.get(id) : undefined;
    const items = id != null ? terminalMenu(id) : null;
    if (!pane || !items) return;
    // xterm keeps its input at the text cursor, for input methods.
    const cursor = pane.element.querySelector(".xterm-helper-textarea")?.getBoundingClientRect();
    const place = cursor && cursor.height > 0 ? cursor : pane.element.getBoundingClientRect();
    openMenu(items, place.left, place.bottom, true);
  }

  /** Closes the menu, giving focus back unless `refocus` is false (F29-7). */
  function closeContextMenu(refocus = true) {
    if (!contextMenu) return;
    const { sidebar } = contextMenu;
    contextMenu = null;
    if (!refocus) return;
    // Back to the sidebar it was opened from, on the selected workspace.
    if (sidebar && !sidebarHidden && entries.length > 0) {
      sidebarFocus = entryRow(selected);
    } else if (sidebarFocus === null) focusActive();
  }

  /** Closes the menu, then runs the item, which may move focus itself (F29-7). */
  function runMenuItem(index: number) {
    const entry = contextMenu?.entries[index];
    closeContextMenu();
    if (entry && entry !== "separator") entry.action();
  }

  /** Handles a key while a menu is open; false lets a ⌘ shortcut through after closing it (F29-6, F29-7). */
  function onContextMenuKey(event: KeyboardEvent): boolean {
    if (!contextMenu) return false;
    if (event.metaKey && !["Meta", "Shift", "Alt", "Control"].includes(event.key)) {
      closeContextMenu();
      return false;
    }
    event.preventDefault();
    event.stopPropagation();
    if (event.isComposing) return true;
    const { entries, highlighted } = contextMenu;
    const items = entries.flatMap((entry, index) => (entry === "separator" ? [] : [index]));
    const at = highlighted === null ? -1 : items.indexOf(highlighted);
    if (event.key === "Escape") closeContextMenu();
    else if (event.key === "ArrowDown") contextMenu.highlighted = items[at < 0 ? 0 : Math.min(at + 1, items.length - 1)] ?? null;
    else if (event.key === "ArrowUp") contextMenu.highlighted = items[at < 0 ? items.length - 1 : Math.max(at - 1, 0)] ?? null;
    else if (event.key === "Enter" && highlighted !== null) runMenuItem(highlighted);
    return true;
  }

  /** A tab's menu: rename, move to the other group, zoom, close (F29-1). */
  function tabContextMenu(event: MouseEvent, tab: Tab) {
    // The rename input keeps its own text menu (F29-5).
    if ((event.target as Element).closest("input")) return;
    // A place left or right, as ⇧⌘← ⇧⌘→ move it, across to the other group at its end (F45, F29-10).
    const steps = [-1, 1].filter((step) => canMoveTab(tab.id, step));
    popupMenu(event, [
      { text: "Rename", key: "⇧⌘R", action: () => startRename(tab.id) },
      ...steps.map((step) => ({
        text: step < 0 ? "Move Left" : "Move Right",
        key: step < 0 ? "⇧⌘←" : "⇧⌘→",
        action: () => {
          activateTab(tab.id);
          moveTab(step);
        },
      })),
      { text: "Zoom", key: "⇧⌘↵", action: () => zoomTab(tab.id) },
      "separator",
      { text: "Close", key: "⌘W", action: () => closeTab(tab.id) },
    ]);
  }

  /** Shows tab `id` zoomed (F28). */
  function zoomTab(id: number) {
    activateTab(id);
    if (!zoomed) toggleZoom();
  }

  /** The tab bar's menu, around its tabs: a new tab of each kind there (F29-4). */
  function tabBarContextMenu(event: MouseEvent, group: Group) {
    if ((event.target as Element).closest(".tab")) return;
    const entry = current;
    if (!entry) return;
    popupMenu(
      event,
      tabKinds.map((kind) => ({
        // The menu bar's capitals, as context menus have them (F33-2).
        text: kind.repo ? `New Terminal in ${kind.label}` : kind.agent ? `New ${kind.label}` : "New Workspace Terminal",
        action: () => openKind(entry, kind, group),
      })),
    );
  }

  /** A workspace's menu, once it is selected, as its dialogs act on the selected one (F29-2). */
  async function workspaceContextMenu(event: MouseEvent, entry: Entry) {
    event.preventDefault();
    const sidebar = sidebarFocus !== null;
    if (entry.key !== selected) await select(entry);
    popupMenu(event, await workspaceMenu(entry), sidebar);
  }

  /** The items of a workspace's menu (F29-2). */
  async function workspaceMenu(entry: Entry): Promise<MenuEntry[]> {
    // In a development build, a checkout of Quas's own repository can run
    // as Quas (D1-2); a packaged Quas finds none.
    const paths = entry.workspace.repos.map((repo) => repo.path);
    const [checkout] = paths.length ? await invoke<string[]>("dev_checkouts", { paths }).catch(() => []) : [];
    const runAs: MenuEntry[] = checkout ? [{ text: "Run This as Quas", action: () => runAsQuas(checkout) }, "separator"] : [];
    return [
      ...runAs,
      { text: "Add Repositories…", key: "⇧⌘A", action: openAddRepositories },
      { text: "Remove Repositories…", key: "⇧⌘⌫", action: openRemoveRepositories },
      "separator",
      { text: "Open in Finder", action: () => invoke("open_in_finder", { path: entry.cwd }).catch(showError) },
      { text: "Copy Path", action: () => invoke("clipboard_write", { text: entry.cwd }).catch(showError) },
      ...(inWorkspace(notices, entry.cwd).length
        ? [{ text: "Clear Notifications", action: () => (notices = clearWorkspaceNotices(notices, entry.cwd)) }]
        : []),
      "separator",
      { text: "Remove Workspace…", key: "⌘⌫", action: openRemoveWorkspace },
    ];
  }

  /**
   * Runs Quas from `checkout` in place of this Quas, which quits at once,
   * without asking; tabs come back as after any restart (D1-3).
   */
  async function runAsQuas(checkout: string) {
    try {
      await invoke("dev_run_as_quas", { checkout });
    } catch (cause) {
      return showError(cause);
    }
    // A restart, not a quit: programs run on for the next Quas (F43, D1-3).
    quitting = true;
    await keepTerminals(true);
    await invoke("quit_restarting");
  }

  /** A terminal's menu: the clipboard, then its tab (F29-3). */
  function terminalContextMenu(event: MouseEvent, id: number) {
    const items = terminalMenu(id);
    if (items) popupMenu(event, items);
  }

  /** The items of a terminal's menu, or null when it has none (F29-3). */
  function terminalMenu(id: number): MenuEntry[] | null {
    const handle = panes.get(id)?.handle;
    if (!handle) return null;
    const selection = handle.selection();
    return [
      ...(selection
        ? [{ text: "Copy", key: "⌘C", action: () => invoke("clipboard_write", { text: selection }).catch(showError) }]
        : []),
      {
        text: "Paste",
        key: "⌘V",
        action: () =>
          invoke<string>("clipboard_read")
            .then((text) => {
              if (text) handle.paste(text);
              handle.focus();
            })
            .catch(showError),
      },
      { text: "Select All", action: () => handle.selectAll() },
      "separator",
      { text: "Zoom Tab", key: "⇧⌘↵", action: () => zoomTab(id) },
      "separator",
      { text: "Bigger Text", key: "⌘=", action: () => changeFontSize(id, 1) },
      { text: "Smaller Text", key: "⌘-", action: () => changeFontSize(id, -1) },
      { text: "Actual Size", key: "⌘0", action: () => changeFontSize(id, 0) },
      "separator",
      { text: "Close Tab", key: "⌘W", action: () => closeTab(id) },
    ];
  }

  /**
   * Everywhere without a menu of its own, right-clicking opens nothing: the
   * webview's menu, with Reload and Inspect Element, is not Quas's (F29-5).
   * Text fields keep theirs, for cutting, copying and pasting.
   */
  function onContextMenu(event: MouseEvent) {
    if (event.defaultPrevented) return;
    const field = (event.target as Element).closest("input, textarea:not(.xterm-helper-textarea)");
    if (!field) event.preventDefault();
  }

  // Each repository's changes in the header (F38): read again shortly after
  // anything may have changed them, never two reads at once, and only for
  // the selected workspace.
  let repoStates = $state<Record<string, RepoStatus>>({});
  let gitTimer: ReturnType<typeof setTimeout> | undefined;
  let gitReading = false;
  let gitAgain = false;

  /** Reads the selected workspace's repositories 0.3 seconds from now, once. */
  function refreshGit() {
    clearTimeout(gitTimer);
    gitTimer = setTimeout(readGit, 300);
  }

  async function readGit() {
    if (gitReading) {
      gitAgain = true;
      return;
    }
    const workspace = current?.workspace;
    if (!workspace) return;
    gitReading = true;
    try {
      const states = await repoStatuses(workspace.repos.map((repo) => repo.path));
      const next: Record<string, RepoStatus> = {};
      workspace.repos.forEach((repo, index) => {
        const state = states[index];
        if (state) next[repo.path] = state;
      });
      if (current?.workspace === workspace) repoStates = next;
    } catch {
      // The header shows no state until a read works.
    } finally {
      gitReading = false;
      if (gitAgain) {
        gitAgain = false;
        refreshGit();
      }
    }
  }

  $effect(() => {
    // Selecting a workspace reads it.
    if (current) refreshGit();
  });

  /** Whether tab `id` belongs to the selected workspace. */
  function inSelected(id: number | undefined): boolean {
    return id !== undefined && panes.get(id)?.entry === selected;
  }

  // Files dropped on a terminal type their paths into it (F30). The system
  // reports drags to the webview, not as DOM events, with positions in
  // physical pixels.
  let dropTarget: HTMLElement | null = null;

  /** The tab whose terminal is at `position`, if any. */
  function tabAt(position: PhysicalPosition): number | null {
    const element = document.elementFromPoint(position.x / devicePixelRatio, position.y / devicePixelRatio)?.closest(".pane");
    for (const [id, pane] of panes) if (pane.element === element) return id;
    return null;
  }

  function outlineDropTarget(id: number | null) {
    const element = id === null ? null : (panes.get(id)?.element ?? null);
    if (element === dropTarget) return;
    dropTarget?.classList.remove("drop-target");
    element?.classList.add("drop-target");
    dropTarget = element;
  }

  async function onDrop(id: number | null, paths: string[]) {
    outlineDropTarget(null);
    const pane = id === null ? undefined : panes.get(id);
    if (id === null || !pane || paths.length === 0) return;
    activateTab(id);
    // Files only Quas may read, such as a screenshot from its thumbnail,
    // are copied where the tab's programs can read them (F30-4).
    const readable = await invoke<string[]>("drop_paths", { paths }).catch(() => paths);
    // The tab may have closed while the files were copied.
    if (panes.get(id) !== pane) return;
    pane.handle.paste(droppedText(readable));
    pane.handle.focus();
  }

  /** Makes tab `id`'s text a point larger (1), smaller (-1) or the default (0) (F31). */
  function changeFontSize(id: number | null | undefined, change: -1 | 0 | 1) {
    if (id == null) return;
    const tab = currentTabs?.tabs.find((candidate) => candidate.id === id);
    const pane = panes.get(id);
    if (!tab || !pane) return;
    const size = changedFontSize(tab.fontSize, change);
    if (size === undefined) delete tab.fontSize;
    else tab.fontSize = size;
    pane.handle.setFontSize(size ?? FONT_SIZE.default);
  }

  function showError(cause: unknown) {
    error = String(cause && typeof cause === "object" && "message" in cause ? cause.message : cause);
  }

  function pickTab(index: number) {
    const kind = tabKinds[index];
    const group = tabMenu?.group ?? 0;
    tabMenu = null;
    if (kind && current) openKind(current, kind, group);
    else focusActive();
  }

  /** Opens a tab of `kind` in `entry`, in `group`. */
  function openKind(entry: Entry, kind: TabKind, group: Group) {
    openTab(entry, kind.agent, group, undefined, undefined, kind.cwd ? { cwd: kind.cwd, name: kind.name } : undefined);
  }

  function onTabMenuKey(event: KeyboardEvent) {
    if (!tabMenu) return;
    event.preventDefault();
    event.stopPropagation();
    const digit = /^Digit([1-9])$/.exec(event.code);
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (event.key === "Escape" || (event.metaKey && event.code === "KeyT")) closeTabMenu();
    else if (step !== 0) tabMenu.highlighted = Math.min(Math.max(tabMenu.highlighted + step, 0), tabKinds.length - 1);
    else if (event.key === "Enter" && !event.isComposing) pickTab(tabMenu.highlighted);
    else if (digit && !event.metaKey && !event.ctrlKey && !event.altKey && Number(digit[1]) <= tabKinds.length) pickTab(Number(digit[1]) - 1);
  }

  // Renaming a tab (F18): the input replacing its title, and what it holds.
  // While it is open, keys go to it.
  /** The tab being renamed, what is typed, and why it cannot be its name (F36-2). */
  let renaming = $state<{ id: number; value: string; problem?: string; at?: { left: number; top: number } } | null>(null);

  /** Checks the typed name as it changes, placing the problem under the input. */
  function onRenameInput(event: Event) {
    if (!renaming || !currentTabs) return;
    const input = event.currentTarget as HTMLInputElement;
    const place = input.getBoundingClientRect();
    renaming.at = { left: place.left, top: place.bottom + 4 };
    renaming.problem = nameProblem(currentTabs, renaming.id, renaming.value);
  }

  /** Opens the rename input on the tab, making it active. */
  function startRename(id: number) {
    const tab = currentTabs?.tabs.find((candidate) => candidate.id === id);
    if (!tab) return;
    // The name is edited in the tab bar, which zooming hides.
    zoomed = false;
    activateTab(id);
    renaming = { id, value: tabLabel(tab) };
  }

  /** Sets the typed name, or with `keep` false the old one stays; focus returns to the terminal. */
  function finishRename(keep: boolean) {
    if (!renaming) return;
    // Checked again now: the tab with that name may have closed since.
    if (currentTabs) renaming.problem = nameProblem(currentTabs, renaming.id, renaming.value);
    // A taken name keeps the input open with its problem shown; an empty
    // one is not set, and the tab keeps its name (F18-2).
    if (keep && renaming.problem) return;
    const { id, value } = renaming;
    renaming = null;
    if (keep && currentTabs) renameTab(currentTabs, id, value);
    focusActive();
  }

  function onRenameKey(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === "Enter") {
      event.preventDefault();
      // ↵ on an empty name does nothing; esc or leaving keeps the old one.
      if (renaming?.value.trim()) finishRename(true);
    } else if (event.key === "Escape") {
      event.preventDefault();
      finishRename(false);
    }
  }

  /** Focuses the input and selects its text, once it is on the page. */
  function selectAll(input: HTMLInputElement) {
    input.focus();
    input.select();
  }

  // The open dialog, if any, with what it needs to show.
  type OpenDialog =
    | { kind: "new" }
    | { kind: "add"; workspace: Workspace; home: string }
    | { kind: "remove-repos"; workspace: Workspace; uncommitted: string[] }
    | { kind: "remove"; workspace: Workspace; uncommitted: string[] }
    | { kind: "quit"; running: Running[] };
  let dialog = $state<OpenDialog | null>(null);

  /**
   * Shows the selected workspace's shown tabs, each in its group's area, and
   * focuses the active one. Other terminals are hidden where they are.
   */
  function show() {
    const state = tabsByEntry[selected];
    for (const [id, pane] of panes) {
      const tab = pane.entry === selected ? state?.tabs.find((candidate) => candidate.id === id) : undefined;
      const visible = !!tab && state?.shown[tab.group] === id;
      const host = tab ? hosts[tab.group] : undefined;
      if (visible && host && pane.element.parentElement !== host) {
        // WebKit drops the focus of a moved element without a blur event, so
        // its terminal would keep showing a focused cursor beside the one
        // that has the focus: let it go first (F20-7).
        if (pane.element.contains(document.activeElement)) (document.activeElement as HTMLElement).blur();
        host.append(pane.element);
      }
      pane.element.hidden = !visible;
    }
    const active = state?.active;
    switchInputSource(active != null && panes.has(active) ? active : null);
    focusActive();
  }

  // Each tab keeps its keyboard input source (F9). macOS shares one across
  // apps, not one per tab, so when the shown tab changes, the source in use is remembered
  // for the tab being left and the one remembered for the new tab is
  // selected. A tab shown for the first time starts in English.
  const inputSources = new Map<number, string>();
  let shownTab: number | null = null;
  let sourceSwitch = Promise.resolve();

  function switchInputSource(next: number | null) {
    if (next === shownTab) return;
    const left = shownTab;
    shownTab = next;
    // In the background the source belongs to the app in front. Leaving the
    // window remembered the tab's, and coming back selects the shown one's.
    if (!document.hasFocus()) return;
    // Run switches in order, so fast tab changes cannot interleave them.
    sourceSwitch = sourceSwitch.then(async () => {
      try {
        const current = await invoke<string | null>("input_source_current");
        if (left !== null && panes.has(left) && current) inputSources.set(left, current);
        if (next !== null) await selectSourceFor(next, current);
      } catch {
        // Without input source access, tabs simply share the source.
      }
    });
  }

  /** Selects the source remembered for `tab`, or English for a tab not shown before. */
  async function selectSourceFor(tab: number, current: string | null) {
    let wanted = inputSources.get(tab);
    if (!wanted) {
      wanted = (await invoke<string | null>("input_source_english")) ?? current ?? undefined;
      if (!wanted) return;
      inputSources.set(tab, wanted);
    }
    if (wanted !== current) await invoke("input_source_select", { id: wanted });
  }

  // Another app may change the input source while Quas is in the
  // background. Remember the shown tab's source when the window is left, and
  // select it again when the window comes back.
  function rememberInputSourceOnLeave() {
    const tab = shownTab;
    if (tab === null) return;
    sourceSwitch = sourceSwitch.then(async () => {
      const current = await invoke<string | null>("input_source_current").catch(() => null);
      if (current && panes.has(tab)) inputSources.set(tab, current);
    });
  }

  function restoreInputSourceOnReturn() {
    const tab = shownTab;
    if (tab === null) return;
    sourceSwitch = sourceSwitch.then(async () => {
      try {
        await selectSourceFor(tab, await invoke<string | null>("input_source_current"));
      } catch {
        // Without input source access, tabs simply share the source.
      }
    });
  }

  // Waits for the page to update first: a terminal cannot take focus while
  // it is still hidden, as it is right after opening a tab in a workspace
  // that had none.
  async function focusActive() {
    sidebarFocus = null;
    // Aide's view has no terminal to take the focus, nor does Settings.
    if (aideShown || settingsShown) return;
    await tick();
    const active = tabsByEntry[selected]?.active;
    // The rename input keeps the focus it took in the same update, and an
    // open context menu keeps keys from the terminal (F29-6).
    if (!dialog && !renaming && !contextMenu && active != null) panes.get(active)?.handle.focus();
  }

  /**
   * Opens a tab in the workspace and makes it active: a terminal, or `agent`
   * running in one, in `group` or the focused group, with `session` if given
   * (F20), else a new one (F22). Returns its id.
   */
  async function openTab(
    entry: Entry,
    agent?: Agent,
    group?: Group,
    session?: string,
    fontSize?: number,
    place?: { cwd?: string; name: string; terminal?: string; title?: string },
  ): Promise<number> {
    tabsByEntry[entry.key] ??= emptyTabs();
    const state = tabsByEntry[entry.key];
    const id = nextTab++;
    const target = addTab(state, id, place?.name ?? agent?.name ?? "Terminal", group, agent?.id);
    const tab = state.tabs.find((candidate) => candidate.id === id);
    // Every tab gets a session id from the start: an agent tab's agent can
    // resume it before its hooks report one (F22-2), and a terminal tab's
    // screen is kept under it (F23).
    if (tab) tab.session = session ?? crypto.randomUUID();
    // The tab's own id, which quasd runs its program under: kept from
    // before, or its first session (F20-9, F43-2).
    if (tab) tab.terminal = place?.terminal ?? tab.session;
    if (tab && fontSize !== undefined) tab.fontSize = fontSize;
    // A terminal tab coming back shows what it showed and offers what it ran.
    const kept =
      session && !agent ? await invoke<KeptTerminal | null>("terminal_kept", { key: session }).catch(() => null) : null;
    // A terminal takes its size from its area when it starts, and the area is
    // hidden while the workspace has no tabs. Let the page show it first, or
    // the program starts at a default 80x24 and draws that small.
    await tick();
    // The tab, or its whole workspace, may be gone by now.
    if (tabsByEntry[entry.key] !== state || !state.tabs.some((other) => other.id === id)) return id;
    show();
    const element = document.createElement("div");
    element.className = "pane";
    hosts[target].append(element);
    // A click in a terminal of the other group makes its tab active.
    element.addEventListener("contextmenu", (event) => terminalContextMenu(event, id));
    element.addEventListener("mousedown", () => {
      if (tabsByEntry[entry.key]?.active !== id) activateTab(id);
    });
    const handle = mountTerminal(
      element,
      {
        cwd: kept?.cwd ?? place?.cwd ?? entry.cwd,
        agent: agent?.id,
        session: tab?.session,
        name: place?.title,
        key: tab?.terminal ?? crypto.randomUUID(),
        kept: kept ?? undefined,
        fontSize,
      },
      {
        onStart: (shell, session) => {
          shells.set(shell, id);
          const pane = panes.get(id);
          if (pane) pane.shell = shell;
          // Its agent moved on to another session while no page showed it (F43-9).
          const shown = tabsByEntry[entry.key]?.tabs.find((candidate) => candidate.id === id);
          if (session && shown?.agent) shown.session = session;
        },
        onExit: () => {
          if (!quitting) closeTab(id);
        },
        onOutput: () => {
          const pane = panes.get(id);
          if (pane) pane.changed = true;
        },
        onCommandEnd: () => {
          if (inSelected(id)) refreshGit();
        },
        onInput: (data) => {
          const key = tabsByEntry[entry.key]?.tabs.find((candidate) => candidate.id === id)?.terminal;
          if (!key) return;
          // Return submits what was typed, and ^C or ^U clears it, which no
          // hook tells of for a command such as /rename; keys such as arrows
          // and esc type nothing (F53-4).
          if (data === "\r" || data === "\x03" || data === "\x15") typedSinceIdle.delete(key);
          else if (!data.startsWith("\x1b")) typedSinceIdle.add(key);
        },
      },
    );
    panes.set(id, { element, handle, entry: entry.key });
    show();
    return id;
  }

  // Each workspace's tabs are kept across restarts (F20), in the webview's
  // storage like the sidebar: a window preference, not workspace state.
  // They are kept by the workspace's directory, since the sandbox and the
  // user's own workspaces share this storage and may use the same names.
  const KEPT_TABS = "quas.tabs:";
  // Settles once the agents are listed: kept tabs name their agents.
  let agentsLoaded: Promise<unknown> = Promise.resolve();

  function readKept(entry: Entry) {
    try {
      return readKeptTabs(JSON.parse(store.getItem(KEPT_TABS + entry.cwd) ?? "null"));
    } catch {
      return null;
    }
  }

  /**
   * Rewrites tabs older versions kept, with each tab's `base`, as today's
   * names (F20-8).
   */
  function rewriteOldKeptTabs() {
    try {
      const keys = Array.from({ length: store.length }, (_, index) => store.key(index) ?? "");
      for (const key of keys) {
        if (!key.startsWith(KEPT_TABS)) continue;
        const raw = store.getItem(key) ?? "";
        if (!raw.includes('"base"')) continue;
        const kept = readKeptTabs(JSON.parse(raw));
        if (kept) store.setItem(key, JSON.stringify(kept));
      }
    } catch {
      // Left as they were; they read the same way.
    }
  }

  // Workspaces whose kept tabs are being brought back. Their tabs open one
  // by one and get their names, groups and active tab only at the end, so
  // keeping them meanwhile would overwrite what is kept with a half-restored
  // state, lost for good if the page reloads before the end (F20-6).
  const restoring = new Set<string>();

  // Keep a workspace's tabs whenever they change. Workspaces not yet
  // brought back, or being brought back, are left as they were kept.
  $effect(() => {
    for (const [key, state] of Object.entries(tabsByEntry)) {
      const entry = entries.find((candidate) => candidate.key === key);
      const kept = JSON.stringify(keepTabs(state));
      if (!entry || restoring.has(key)) continue;
      try {
        if (state.tabs.length === 0) store.removeItem(KEPT_TABS + entry.cwd);
        else store.setItem(KEPT_TABS + entry.cwd, kept);
      } catch {
        // Tabs are then simply not kept.
      }
    }
  });

  /** Drops the tabs kept for workspaces that were there and are gone (F20-5). */
  function forgetRemoved(before: Entry[], after: Entry[]) {
    const remaining = new Set(after.map((entry) => entry.cwd));
    for (const entry of before) {
      if (remaining.has(entry.cwd)) continue;
      // Its notifications leave the page's store for the kept history, not for nothing.
      keepHistory(notices.filter((notice) => notice.workspace === entry.cwd));
      notices = removeWorkspaceNotices(notices, entry.cwd);
      // Agent sessions have nothing kept by Quas; forgetting them is harmless.
      const keys = readKept(entry)?.tabs.flatMap((tab) => (tab.session ? [tab.session] : [])) ?? [];
      if (keys.length) invoke("terminal_forget", { keys }).catch(() => {});
      try {
        store.removeItem(KEPT_TABS + entry.cwd);
      } catch {
        // Nothing kept to drop.
      }
    }
  }

  /**
   * Keeps what each terminal tab shows whose output changed since it was
   * last kept, with its directory and command (F23, F24). `all` keeps every
   * terminal tab, for when the page goes away.
   */
  function keepTerminals(all = false): Promise<unknown> {
    const writes: Promise<unknown>[] = [];
    for (const [id, pane] of panes) {
      if (pane.shell === undefined || (!pane.changed && !all)) continue;
      const tab = tabsByEntry[pane.entry]?.tabs.find((candidate) => candidate.id === id);
      if (!tab?.session || tab.agent) continue;
      pane.changed = false;
      writes.push(
        invoke("terminal_keep", {
          id: pane.shell,
          key: tab.session,
          screen: pane.handle.serialize(),
          typed: pane.handle.command(),
        }).catch(() => {}),
      );
    }
    return Promise.all(writes);
  }

  /**
   * Quit was asked for (F26): quits at once when no terminal tab runs a
   * program, else asks, listing them. Asked again while asking, it quits.
   */
  async function onQuitRequested() {
    if (dialog?.kind === "quit") return quit();
    const terminals = new Map<number, Running>();
    for (const [id, pane] of panes) {
      const tab = tabsByEntry[pane.entry]?.tabs.find((candidate) => candidate.id === id);
      if (pane.shell === undefined || !tab || tab.agent) continue;
      const workspace = entries.find((entry) => entry.key === pane.entry)?.name ?? "";
      terminals.set(pane.shell, { workspace, tab: tabLabel(tab), command: pane.handle.command() ?? "" });
    }
    // Agents in the middle of a turn, which quitting ends (F43-6, F26-1).
    const agents: Running[] = [];
    // Of any workspace, opened or not (F49-3).
    for (const key of workingAgents) {
      const found = tabByKey(key);
      if (found?.agent) agents.push({ workspace: found.entry.name, tab: found.name, command: "working on a prompt" });
    }
    const jobs = await invoke<[number, string][]>("quit_jobs", { ids: [...terminals.keys()] }).catch(() => []);
    if (jobs.length === 0 && agents.length === 0) return quit();
    // The line as typed, when the shell reported it, else the job's process.
    dialog = {
      kind: "quit",
      running: [
        ...agents,
        ...jobs.map(([shell, command]) => {
          const running = terminals.get(shell)!;
          return { ...running, command: running.command || command };
        }),
      ],
    };
  }

  /**
   * Agent tabs whose agent is in the middle of a turn, as its hooks report,
   * by the id their program runs under, opened or not (F26-1, F48, F49).
   */
  const workingAgents = new SvelteSet<string>();

  /** Whether an agent tab of the workspace is at work, its tabs opened or only kept (F48-2, F49-1). */
  function workingIn(entry: Entry): boolean {
    const state = tabsByEntry[entry.key];
    if (state) return state.tabs.some((tab) => tab.terminal !== undefined && workingAgents.has(tab.terminal));
    return readKept(entry)?.tabs.some((tab) => workingAgents.has(tab.terminal ?? tab.session ?? "")) ?? false;
  }

  // Set once quitting is decided: programs ending then were ended by it,
  // and their tabs stay as they are kept (F20, F26).
  let quitting = false;

  /** Keeps what every terminal tab shows, then quits (F26-3). */
  async function quit() {
    quitting = true;
    await keepTerminals(true);
    await storeWritten();
    await invoke("quit_confirm");
  }

  function cancelQuit() {
    invoke("quit_cancel").catch(() => {});
    closeDialog();
  }

  /** Every tab session kept, of every workspace. */
  function keptSessions(): string[] {
    const keys: string[] = [];
    try {
      for (let index = 0; index < store.length; index++) {
        const name = store.key(index);
        if (!name?.startsWith(KEPT_TABS)) continue;
        const kept = readKeptTabs(JSON.parse(store.getItem(name) ?? "null"));
        for (const tab of kept?.tabs ?? []) if (tab.session) keys.push(tab.session);
      }
    } catch {
      // Then nothing is known to be kept, and pruning only drops old files.
    }
    return keys;
  }

  /** Brings back a workspace's kept tabs, each starting its program again. */
  async function restoreTabs(entry: Entry, kept: NonNullable<ReturnType<typeof readKept>>) {
    restoring.add(entry.key);
    try {
      tabsByEntry[entry.key] = emptyTabs();
      const ids: number[] = [];
      for (const tab of kept.tabs) {
        const agent = agents.find((candidate) => candidate.id === tab.agent);
        // Its kept name (F20-8); its directory comes back with its screen (F24).
        // Tabs kept before keys were kept used their session as one (F43).
        const terminal = tab.terminal ?? tab.session;
        const id = await openTab(entry, agent, tab.group, tab.session, tab.fontSize, { name: tab.name, terminal });
        ids.push(id);
        // An agent no longer listed runs a terminal, but stays kept as it was.
        const opened = tabsByEntry[entry.key]?.tabs.find((candidate) => candidate.id === id);
        if (!agent && opened && tab.agent) {
          opened.agent = tab.agent;
          if (tab.session) opened.session = tab.session;
        }
      }
      arrangeKept(tabsByEntry[entry.key], ids, kept);
    } finally {
      restoring.delete(entry.key);
    }
    await tick();
    show();
  }

  /** Ends the tab's program and removes the tab; a neighbor becomes active. */
  function closeTab(id: number) {
    const pane = panes.get(id);
    if (!pane) return;
    // A ⌃Tab walk ends showing nothing new: the recent order changes under
    // it (F21-4).
    clearTimeout(listTimer);
    switching = null;
    // A removed input sends no blur, so its rename would never finish.
    if (renaming?.id === id) renaming = null;
    // Closing a tab of the selected workspace needs the whole layout (F28-4).
    if (pane.entry === selected) zoomed = false;
    pane.handle.dispose();
    pane.element.remove();
    panes.delete(id);
    inputSources.delete(id);
    for (const [shell, tab] of shells) if (tab === id) shells.delete(shell);
    const state = tabsByEntry[pane.entry];
    // What a closed terminal tab showed is not kept any more (F23-3).
    const tab = state?.tabs.find((candidate) => candidate.id === id);
    if (tab?.session && !tab.agent) invoke("terminal_forget", { keys: [tab.session] }).catch(() => {});
    if (tab?.terminal) workingAgents.delete(tab.terminal);
    // A closed tab's notification has nowhere to go (F47-6).
    if (tab?.terminal) notices = removeTabNotice(notices, tab.terminal);
    if (!state || !removeTab(state, id)) return;
    show();
  }

  /** Whether tab `id` can move `step` places, as moveTab would move it once active. */
  function canMoveTab(id: number, step: number): boolean {
    const state = tabsByEntry[selected];
    if (!state) return false;
    const trial = $state.snapshot(state) as Tabs;
    trial.active = id;
    return moveActive(trial, step);
  }

  /** Moves the active tab one place, into the other group from its end (F45). */
  function moveTab(step: number) {
    return moveWith((state) => moveActive(state, step));
  }

  async function moveWith(move: (state: Tabs) => boolean) {
    const state = tabsByEntry[selected];
    const split = state?.tabs.some((tab) => tab.group === 1) ?? false;
    if (!state || !move(state)) return;
    // A right group made anew starts half and half, whatever the last split was (F27-4).
    if (!split && state.tabs.some((tab) => tab.group === 1)) saveGroupSplit(GROUP_SPLIT.even);
    // The right group's area appears with its first tab; show once it has.
    await tick();
    show();
  }

  // Carrying a tab with the pointer (F46): where it would go, as it moves.
  type TabDrop =
    | { kind: "place"; group: Group; index: number; before: number | null }
    | { kind: "split"; side: Group }
    | { kind: "join"; group: Group };
  let carried = $state<{ id: number; drop: TabDrop | null } | null>(null);

  /** Starts carrying the tab once the pointer moves a few pixels; until then a press stays a click. */
  function startTabDrag(event: PointerEvent, id: number) {
    if (event.button !== 0 || (event.target as Element).closest(".close-tab, input")) return;
    const start = { x: event.clientX, y: event.clientY };
    const move = (moved: PointerEvent) => {
      if (!carried) {
        if (Math.hypot(moved.clientX - start.x, moved.clientY - start.y) < 4) return;
        carried = { id, drop: null };
        document.body.classList.add("carrying");
      }
      carried.drop = tabDropAt(id, moved.clientX, moved.clientY);
    };
    const end = (dropping: boolean) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", drop);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("blur", cancel);
      const was = carried;
      carried = null;
      document.body.classList.remove("carrying");
      if (dropping && was?.drop) dropTab(was.id, was.drop);
    };
    const drop = () => end(true);
    const cancel = () => end(false);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", drop);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("blur", cancel);
  }

  /** Where tab `id` would go, dropped at the point, or null where nothing would move (F46). */
  function tabDropAt(id: number, x: number, y: number): TabDrop | null {
    const state = tabsByEntry[selected];
    const tab = state?.tabs.find((candidate) => candidate.id === id);
    const under = document.elementFromPoint(x, y);
    if (!state || !tab || !under) return null;
    const bar = under.closest<HTMLElement>(".tabbar[data-group]");
    if (bar) {
      const group = Number(bar.dataset.group) as Group;
      const own = state.tabs.filter((candidate) => candidate.group === group);
      const others = own.filter((candidate) => candidate !== tab);
      const over = under.closest<HTMLElement>(".tab[data-tab]");
      let index = others.length;
      if (over) {
        const target = others.find((candidate) => candidate.id === Number(over.dataset.tab));
        if (!target) return null;
        // It takes the tab's place, which moves toward where it came from.
        index = others.indexOf(target) + (tab.group === group && own.indexOf(tab) < own.indexOf(target) ? 1 : 0);
      }
      if (tab.group === group && own.indexOf(tab) === index) return null;
      return { kind: "place", group, index, before: others[index]?.id ?? null };
    }
    const area = under.closest<HTMLElement>(".terminals[data-group]");
    if (!area) return null;
    if (!state.tabs.some((candidate) => candidate.group === 1)) {
      if (state.tabs.length < 2) return null;
      const rect = area.getBoundingClientRect();
      return { kind: "split", side: x < rect.left + rect.width / 2 ? 0 : 1 };
    }
    const group = Number(area.dataset.group) as Group;
    return group === tab.group ? null : { kind: "join", group };
  }

  function dropTab(id: number, drop: TabDrop) {
    return moveWith((state) =>
      drop.kind === "split"
        ? splitOff(state, id, drop.side)
        : placeTab(state, id, drop.group, drop.kind === "join" ? Infinity : drop.index),
    );
  }

  /** The part of a group's terminals a carried tab would go to, as left and width in percent. */
  function dropZone(group: Group): { left: number; width: number } | null {
    const drop = carried?.drop;
    if (drop?.kind === "split" && group === 0) return { left: drop.side === 0 ? 0 : 50, width: 50 };
    if (drop?.kind === "join" && drop.group === group) return { left: 0, width: 100 };
    return null;
  }

  /** Shows the tab; `used` false leaves the recent order alone, for ⌃Tab. */
  function activateTab(id: number, used = true) {
    const state = tabsByEntry[selected];
    if (state && activate(state, id, used)) show();
  }

  // ⌃Tab walks the recent order while Ctrl is held, like ⌘Tab between apps:
  // one press reaches the previous tab, more presses go further back, and
  // releasing Ctrl shows the tab reached and makes it the most recent one.
  // So single presses alternate between the last two tabs. Held a moment,
  // or pressed twice, it lists the tabs it walks (F21).
  let switching = $state<Switching | null>(null);
  let listTimer: ReturnType<typeof setTimeout> | undefined;

  /** The tabs the open list shows, most recently used first. */
  const switchList = $derived.by(() => {
    if (!switching?.listed) return [];
    const state = tabsByEntry[switching.entry];
    if (!state) return [];
    return state.recent.flatMap((id) => state.tabs.find((tab) => tab.id === id) ?? []);
  });
  /** Whether the recent tabs list names each tab's group: the window is split (F21-2). */
  const switchSplit = $derived(switchList.some((tab) => tab.group === 1) && switchList.some((tab) => tab.group === 0));

  function switchRecent(step: number) {
    const state = tabsByEntry[selected];
    if (!state || state.recent.length < 2) return;
    const starting = switching?.entry !== selected;
    switching = stepSwitch(switching, selected, state.recent.length, step);
    if (starting) {
      clearTimeout(listTimer);
      listTimer = setTimeout(() => {
        if (switching) switching.listed = true;
      }, LIST_DELAY_MS);
    }
    // The walk only moves where it has reached; releasing ⌃ shows that tab
    // (F7-5, F21-3).
  }

  function finishSwitch() {
    clearTimeout(listTimer);
    if (!switching) return;
    const entry = switching.entry;
    const state = tabsByEntry[entry];
    const reached = state?.recent[switching.index];
    switching = null;
    if (!state || reached === undefined) return;
    // The tab highlighted in the list is shown only now.
    if (entry === selected) activateTab(reached);
    else if (state.active === reached) remember(state, reached);
  }

  /** Moves to the next (1) or previous (-1) tab, left group first, wrapping around. */
  function cycleTab(step: number) {
    const state = tabsByEntry[selected];
    const target = state ? cycleTarget(state, step) : null;
    if (target !== null) activateTab(target);
  }

  // The selected workspace, kept by its directory like tabs, so a restart
  // comes back to it (F41).
  const SELECTED_KEY = "quas.selectedWorkspace";

  /** The kept workspace if it still exists, else the first (F41-1, F41-3). */
  function startEntry(): Entry | undefined {
    let cwd: string | null = null;
    try {
      cwd = store.getItem(SELECTED_KEY);
    } catch {
      // Nothing kept; the first one.
    }
    return entries.find((entry) => entry.cwd === cwd) ?? entries[0];
  }

  async function select(entry: Entry | undefined) {
    leaveAide();
    sidebarFocus = null;
    selected = entry?.key ?? "";
    if (entry) {
      try {
        store.setItem(SELECTED_KEY, entry.cwd);
      } catch {
        // Still selected; it is only not kept.
      }
    }
    await tick();
    // A workspace comes back with the tabs it had (F20), or starts with an
    // agent (docs/backlog.md has choosing which).
    if (entry && !tabsByEntry[entry.key]) await agentsLoaded;
    if (entry && !tabsByEntry[entry.key]) {
      const kept = readKept(entry);
      if (kept) restoreTabs(entry, kept);
      else openTab(entry, agents[0]);
    } else show();
  }

  async function refresh() {
    const previous = entries;
    try {
      entries = await listEntries();
      error = null;
    } catch (cause) {
      error = String(cause);
      return;
    }
    const keys = new Set(entries.map((entry) => entry.key));
    for (const key of Object.keys(tabsByEntry)) {
      if (keys.has(key)) continue;
      for (const tab of [...tabsByEntry[key].tabs]) closeTab(tab.id);
      delete tabsByEntry[key];
    }
    forgetRemoved(previous, entries);
    if (!keys.has(selected)) await select(startEntry());
  }

  /** Opens a dialog once what it needs has loaded. */
  async function open(load: () => Promise<OpenDialog>) {
    if (dialog) return;
    try {
      dialog = await load();
    } catch (cause) {
      error = String(cause && typeof cause === "object" && "message" in cause ? cause.message : cause);
    }
  }

  function openNewWorkspace() {
    open(async () => {
      return { kind: "new" };
    });
  }

  function openAddRepositories() {
    const workspace = current?.workspace;
    if (!workspace) return;
    open(async () => {
      return { kind: "add", workspace, home: await homeDir() };
    });
  }

  function openRemoveRepositories() {
    const workspace = current?.workspace;
    if (!workspace) return;
    open(async () => ({ kind: "remove-repos", workspace, uncommitted: await uncommittedRepos(workspace.name) }));
  }

  function openRemoveWorkspace() {
    const workspace = current?.workspace;
    if (!workspace) return;
    open(async () => ({ kind: "remove", workspace, uncommitted: await uncommittedRepos(workspace.name) }));
  }

  // Each action rejects with the reason, which its dialog shows.
  async function create(name: string, repos: string[], branch: string) {
    await createWorkspace(name, repos, branch);
    dialog = null;
    await refresh();
    await select(entries.find((entry) => entry.key === entryKey(name)));
  }

  async function add(workspace: Workspace, repos: string[], branch: string) {
    await addRepositories(workspace.name, repos, branch);
    closeDialog();
    await refresh();
  }

  async function removeRepos(workspace: Workspace, repos: string[], force: boolean) {
    await removeRepositories(workspace.name, repos, force);
    closeDialog();
    await refresh();
  }

  async function remove(workspace: Workspace, force: boolean) {
    await removeWorkspace(workspace.name, force);
    dialog = null;
    // Refreshing closes the removed workspace's tabs and selects another.
    await refresh();
    focusActive();
  }

  function closeDialog() {
    dialog = null;
    focusActive();
  }

  function onKeydown(event: KeyboardEvent) {
    // A dialog and the rename input handle their own keys.
    if (dialog || renaming) return;
    // Settings takes the keys while open: esc closes it, others do nothing (F52-1).
    if (settingsShown) {
      if (event.key === "Escape" && !event.isComposing) closeSettings();
      // Its own keys: the manifest, api.slack.com, connecting, Tab between fields.
      else if (settingsPanel?.onKey(event)) event.preventDefault();
      // Its own fields still take what is typed in them.
      else if (event.key !== "Tab" && !(event.target as Element | null)?.closest?.(".settings input, .settings textarea")) event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (isContextMenuKey(event)) {
      // The terminal never gets it (F40-1); with the new tab menu open it does nothing (F40-3).
      event.preventDefault();
      event.stopPropagation();
      // A held key repeats; one menu is enough.
      if (!tabMenu && !event.repeat) openMenuFromKeyboard();
      return;
    }
    if (onContextMenuKey(event)) return;
    if (tabMenu) return onTabMenuKey(event);
    if (onSidebarKey(event)) return;
    if (event.metaKey && !event.shiftKey && !event.altKey && !event.ctrlKey && event.code === "Slash") {
      event.preventDefault();
      event.stopPropagation();
      toggleAide();
      return;
    }
    if (aideShown) {
      if (onAideKey(event)) return;
      // The view has no tabs and is no workspace: their keys do nothing there.
      const forTabs =
        recentTabStep(event) !== 0 ||
        tabShortcut(event) !== null ||
        moveTabStep(event) !== 0 ||
        isAddRepositoriesShortcut(event) ||
        isRemoveRepositoriesShortcut(event) ||
        isRemoveWorkspaceShortcut(event) ||
        isFocusSidebarShortcut(event);
      if (forTabs) {
        event.preventDefault();
        event.stopPropagation();
        return;
      }
    }
    const recentStep = recentTabStep(event);
    if (recentStep !== 0) {
      // Captured before the terminal sees it.
      event.preventDefault();
      event.stopPropagation();
      switchRecent(recentStep);
      return;
    }
    const shortcuts: [(event: KeyboardEvent) => boolean, () => void][] = [
      [isNewWorkspaceShortcut, openNewWorkspace],
      [isAddRepositoriesShortcut, openAddRepositories],
      [isRemoveRepositoriesShortcut, openRemoveRepositories],
      [isRemoveWorkspaceShortcut, openRemoveWorkspace],
      [isFocusSidebarShortcut, focusSidebar],
    ];
    const action = shortcuts.find(([matches]) => matches(event))?.[1];
    if (action) {
      event.preventDefault();
      event.stopPropagation();
      action();
      return;
    }
    const tabAction = tabShortcut(event);
    if (tabAction) {
      event.preventDefault();
      event.stopPropagation();
      if (!current) return;
      if (tabAction === "new") openTabMenu();
      else if (tabAction === "rename" && currentTabs?.active != null) startRename(currentTabs.active);
      else if (tabAction === "close" && currentTabs?.active != null) closeTab(currentTabs.active);
      else if (tabAction === "next") cycleTab(1);
      else if (tabAction === "previous") cycleTab(-1);
      return;
    }
    const step = moveTabStep(event);
    if (step) {
      event.preventDefault();
      event.stopPropagation();
      moveTab(step);
      return;
    }
    const entry = entryForShortcut(event, entries);
    if (!entry) return;
    event.preventDefault();
    event.stopPropagation();
    select(entry);
  }

  // Clicking anywhere but a control or a terminal keeps keyboard focus where
  // it is, so a stray click never leaves the keyboard without a target.
  function onMousedown(event: MouseEvent) {
    // A click outside the new tab menu closes it.
    if (tabMenu && !(event.target as Element).closest(".tab-menu, .new-tab")) closeTabMenu();
    // A click outside the context menu closes it; a right-click then opens
    // the menu where it is, if any (F29-7).
    if (contextMenu && !(event.target as Element).closest(".context-menu")) closeContextMenu();
    // A click outside the focused sidebar ends its focus (F39-3).
    if (sidebarFocus !== null && !(event.target as Element).closest("nav")) sidebarFocus = null;
    if (!(event.target as Element).closest("button, input, textarea, .pane, .aide-preview")) event.preventDefault();
  }

  function onKeyup(event: KeyboardEvent) {
    if (event.key === "Control") finishSwitch();
  }

  async function onFocus() {
    windowFocused = true;
    refreshGit();
    restoreInputSourceOnReturn();
    await refresh();
    focusActive();
  }

  function onBlur() {
    windowFocused = false;
    closeContextMenu(false);
    finishSwitch();
    rememberInputSourceOnLeave();
  }

  // WebKit now and then loses a button's release, as when a click brings the
  // window forward: the press then seems held, and moving alone drags a tab,
  // an edge or a selection. A move with no button down while a press is held
  // ends it with the release that was lost, sent where the press went.
  onMount(() => {
    let pressed: Element | null = null;
    const press = (event: PointerEvent) => (pressed = event.target instanceof Element ? event.target : document.body);
    const release = () => (pressed = null);
    const moved = (event: PointerEvent) => {
      if (!pressed || event.buttons !== 0) return;
      const target = pressed.isConnected ? pressed : document.body;
      pressed = null;
      const at = { clientX: event.clientX, clientY: event.clientY, bubbles: true, cancelable: true, view: window };
      target.dispatchEvent(new PointerEvent("pointerup", { ...at, pointerId: event.pointerId, pointerType: event.pointerType, isPrimary: true }));
      target.dispatchEvent(new MouseEvent("mouseup", at));
    };
    window.addEventListener("pointerdown", press, true);
    window.addEventListener("pointerup", release, true);
    window.addEventListener("pointercancel", release, true);
    window.addEventListener("pointermove", moved, true);
    return () => {
      window.removeEventListener("pointerdown", press, true);
      window.removeEventListener("pointerup", release, true);
      window.removeEventListener("pointercancel", release, true);
      window.removeEventListener("pointermove", moved, true);
    };
  });

  onMount(() => {
    rewriteOldKeptTabs();
    // Terminal tabs are kept every few seconds while their output changes,
    // and all once more when the page goes away (F23-1).
    const keeping = setInterval(() => keepTerminals(), 5000);
    const gitPoll = setInterval(refreshGit, 30_000);
    const keepAll = () => keepTerminals(true);
    addEventListener("pagehide", keepAll);
    invoke("terminal_prune", { keys: keptSessions() }).catch(() => {});
    // A page that reloaded while asking about quitting leaves no question open.
    invoke("quit_cancel").catch(() => {});
    // Refreshing clears `error`, so an agent list failure is shown after it.
    let agentError: string | null = null;
    agentsLoaded = listAgents()
      .then((list) => (agents = list))
      .catch((cause) => (agentError = String(cause)));
    agentsLoaded
      .then(refresh)
      .then(() => {
        if (agentError) error = agentError;
        select(startEntry());
      });
    // Agent tabs follow the session their hooks report, such as after
    // /clear (F22-4). Statuses are not shown for now.
    const ticking = setInterval(() => (now = Date.now()), 30_000);
    const stopListening = listen<{
      terminal: number | null;
      key: string;
      status: string;
      event?: string;
      detail?: string | null;
      text?: string | null;
      session?: string | null;
    }>("agent-status", ({ payload }) => {
      // Every report names its tab's id; one not opened has no terminal (F49-1).
      // Quitting asks while an agent is in the middle of a turn (F26-1).
      if (payload.status === "working") workingAgents.add(payload.key);
      else workingAgents.delete(payload.key);
      lastAgentEvent.set(payload.key, { event: payload.event ?? "", detail: payload.detail ?? "" });
      // Stopped or started afresh, its prompt is empty again (F53-4).
      if (["Stop", "StopFailure", "SessionStart", "UserPromptSubmit"].includes(payload.event ?? "")) typedSinceIdle.delete(payload.key);
      onAgentActivity(payload.key, payload.event ?? "", payload.detail, payload.text);
      const id = payload.terminal === null ? undefined : shells.get(payload.terminal);
      if (id === undefined) return;
      const tab = Object.values(tabsByEntry)
        .flatMap((state) => state.tabs)
        .find((tab) => tab.id === id);
      // Only an agent tab follows a reported session; a terminal tab's id
      // names its kept screen (ADR 0011), even while it runs claude itself.
      if (tab?.agent && payload.session) tab.session = payload.session;
      // An agent used a tool or ended its turn: files may have changed (F38-2).
      if (inSelected(id)) refreshGit();
    });
    // A notification clicked in Notification Center goes to its tab (F47-8).
    const stopNoticeClicks = listen<string>("notice-clicked", ({ payload }) => {
      const notice = notices.find((candidate) => candidate.terminal === payload && !candidate.dismissed);
      const entry = entries.find((candidate) => candidate.cwd === notice?.workspace);
      if (notice && entry) openNotice(entry, notice);
    });
    const stopMenu = listen<string>("menu", ({ payload }) => onMenu(payload));
    readSlack();
    const stopSlack = listen<SlackFound>("aide-slack", ({ payload }) => (slackFound = [...slackFound, payload]));
    invoke<SlackStatus>("slack_status").then((state) => (slackStatus = state)).catch(() => {});
    const stopSlackStatus = listen<SlackStatus>("slack-status", ({ payload }) => (slackStatus = payload));
    invoke<boolean>("aide_polled_before").then((before) => (polledBefore = before)).catch(() => {});
    const stopUsage = listen<unknown>("claude-usage", ({ payload }) => {
      claudeUsage = readUsage(payload, Date.now()) ?? claudeUsage;
    });
    const stopQuit = listen("quit-requested", () => onQuitRequested());
    const stopDrops = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "leave") outlineDropTarget(null);
      else if (payload.type === "drop") onDrop(tabAt(payload.position), payload.paths);
      else outlineDropTarget(tabAt(payload.position));
    });
    return () => {
      keepAll();
      clearInterval(keeping);
      clearInterval(gitPoll);
      clearInterval(ticking);
      removeEventListener("pagehide", keepAll);
      stopListening.then((stop) => stop());
      stopMenu.then((stop) => stop());
      stopSlack.then((stop) => stop());
      stopSlackStatus.then((stop) => stop());
      stopNoticeClicks.then((stop) => stop());
      stopUsage.then((stop) => stop());
      stopQuit.then((stop) => stop());
      stopDrops.then((stop) => stop());
      // The page goes, as when Svelte replaces it while Quas is developed:
      // programs run on for the next one (F43-3).
      for (const pane of panes.values()) pane.handle.release();
    };
  });
</script>

<svelte:window onkeydowncapture={onKeydown} onkeyupcapture={onKeyup} onfocus={onFocus} onblur={onBlur} onresize={() => (tabMenu = null)} oncontextmenu={onContextMenu} />

<div class="app" class:zoomed role="presentation" onmousedown={onMousedown}>
  {#if !sidebarHidden}
    <nav aria-label="Workspaces" style:flex-basis="{sidebarWidth}px">
      <div class="brand">
        <span>Quas</span>
        <span class="brand-keys">
          <span class="key-hint" use:tip={"Narrower (⌘[), wider (⌘]), default width (⌘\\)"}>
            Width <kbd>⌘[</kbd><kbd>⌘]</kbd><kbd>⌘\</kbd>
          </span>
          <button class="tool hide" onclick={toggleSidebar}>Hide <kbd>⌘B</kbd></button>
        </span>
      </div>
      <!-- Aide, experimental: what it gathered since last looked at. -->
      <div class="aide-entry">
        <button class:highlighted={sidebarFocus === AIDE_ROW} onclick={toggleAide}>
          <span class="name titled">Aide <span class="experimental">Experimental</span></span>
          <!-- What needs the user, filled, then done work to review, outlined: one unit. -->
          {#if aideNew || aideReview}
            <span class="aide-marks" use:tip={aideMarks}>
              {#if aideNew}<span class="aide-count">{aideNew}</span>{/if}
              {#if aideReview}<span class="aide-review">✓{aideReview}</span>{/if}
            </span>
          {/if}
          <!-- A source that needs the user, not counted (F50-11). -->
          {#if slackTrouble?.kind === "user"}<span class="aide-alert" role="img" aria-label={slackTrouble.text} use:tip={slackTrouble.text}>!</span>{/if}
          <kbd>⌘/</kbd>
        </button>
      </div>
      <ul>
        {#each entries as entry, index (entry.key)}
          {@const row = sidebarRows.findIndex((candidate) => candidate.entry === entry && !candidate.notice)}
          <li>
            <button
              class:selected={entry.key === selected}
              class:highlighted={row === sidebarFocus}
              data-row={row}
              onclick={() => select(entry)}
              oncontextmenu={(event) => workspaceContextMenu(event, entry)}
            >
              <span class="name">{entry.name}</span>
              {#if workingIn(entry)}<span class="working" role="img" aria-label="An agent is at work"></span>
              {:else if toReviewIn(notices, entry.cwd)}<span class="review-dot" role="img" aria-label="Done work to review"></span>{/if}
              {#if index < 9}<kbd>⌘{index + 1}</kbd>{/if}
            </button>
            <!-- Its agents' notifications, newest first (F47-3). -->
            {#each inWorkspace(notices, entry.cwd) as notice (`${notice.terminal}:${notice.at}`)}
              {@const noticeRow = sidebarRows.findIndex((candidate) => candidate.notice === notice)}
              <div
                class="notice {notice.kind}"
                class:read={notice.read}
                class:highlighted={noticeRow === sidebarFocus}
                data-row={noticeRow}
              >
                <button
                  class="notice-open"
                  onmouseenter={() => pointNotice(noticeRow)}
                  onmouseleave={() => pointNotice(null)}
                  onclick={() => openNotice(entry, notice)}
                  oncontextmenu={(event) => noticeContextMenu(event, entry, notice)}
                >
                  <span class="notice-line">
                    <span class="notice-tab">{noticeTabName(entry, notice)}</span>
                    <span class="notice-ago">{ago(notice.at, now)}</span>
                  </span>
                  <!-- Its kind's icon, then what it is about (F47-9), or its kind when kept without that. -->
                  <span class="notice-line">
                    <span class="notice-mark {notice.kind}" aria-label={notice.kind === "input" ? "Needs input" : "Done"}
                      >{notice.kind === "input" ? "●" : "✓"}</span
                    >
                    <span class="notice-about">{notice.detail ?? (notice.kind === "input" ? "Needs input" : "Done")}</span>
                  </span>
                </button>
              </div>
            {/each}
          </li>
        {/each}
      </ul>
      {#if sidebarFocus !== null}
        <p class="key-hint nav-keys">
          Move <kbd>↑↓</kbd> Open <kbd>↵</kbd>{#if sidebarRows[sidebarFocus]?.notice}
            Done <kbd>⌫</kbd>{/if}
        </p>
      {:else if entries.length > 0}
        <p class="key-hint nav-keys">
          <span use:tip={"Move between workspaces with the arrows"}>Focus <kbd>⇧⌘E</kbd></span>
        </p>
      {/if}
      <button class="tool new" onclick={openNewWorkspace}>New workspace <kbd>⌘N</kbd></button>
      {#if error}<p class="error">{error}</p>{/if}
      <!-- The sidebar's foot: Settings (F52-6), then Claude's usage, as the agents last told it (F51-3). -->
      <div class="sidebar-foot">
      <button class="tool settings" tabindex="-1" onclick={openSettings}>Settings <kbd>⌘,</kbd></button>
      {#if claudeUsage && usageRows.length}
        <div class="usage" use:tip={usageTip(claudeUsage, now)}>
          {#each usageRows as row (row.label)}
            <!-- The meter fills to the use; the mark shows how much of the window has passed. -->
            <div class="limit {row.level}" class:stale={row.stale}>
              <span class="limit-label">{row.label}</span>
              <span class="meter" style:--used="{row.used}%" style:--pace={row.pace === null ? null : `${row.pace}%`} class:paced={row.pace !== null}></span>
              <b>{row.percent}</b>
              <span class="limit-left">{row.left}</span>
            </div>
          {/each}
        </div>
      {/if}
      </div>
    </nav>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="resizer"
      use:tip={"Drag to resize (⌘[ ⌘]); double-click for the default width (⌘\\)"}
      onpointerdown={startResize}
      ondblclick={() => saveSidebarWidth(SIDEBAR_WIDTH.default)}
    ></div>
  {/if}

  <main>
    {#if switchList.length}
      <!-- The recent tabs ⌃Tab walks, while Ctrl is held (F21), over the window dimmed. -->
      <div class="switcher-backdrop" aria-hidden="true"></div>
      <div class="switcher" role="listbox" aria-label="Recent tabs">
        <div class="switch-tiles">
          {#each switchList as tab, index (tab.id)}
            {@const notice = unreadNotice(tab)}
            <div class="switch-tile" role="option" aria-selected={index === switching?.index} class:highlighted={index === switching?.index}>
              <span class="switch-kind" class:agent={tab.agent} aria-label={tab.agent ? "Agent" : "Terminal"}>{tab.agent ? "✱" : ">_"}</span>
              <span class="switch-label">{tabLabel(tab)}</span>
              <span class="switch-meta">
                {#if tab.terminal && workingAgents.has(tab.terminal)}
                  <span class="working" role="img" aria-label="At work"></span>
                {:else if notice}
                  <span class="notice-mark {notice.kind}" aria-label={notice.kind === "input" ? "Needs input" : "Done"}>{notice.kind === "input" ? "●" : "✓"}</span>
                {/if}
                {#if switchSplit}
                  <!-- The window split in two, the tab's half filled. -->
                  <svg class="switch-group" viewBox="0 0 16 11" role="img" aria-label={tab.group === 1 ? "Right group" : "Left group"}>
                    <rect x="0.5" y="0.5" width="15" height="10" rx="1.5" fill="none" stroke="currentColor" />
                    <rect x={tab.group === 1 ? 8 : 0.5} y="0.5" width="7.5" height="10" rx="1.5" fill="currentColor" />
                    <line x1="8" y1="0.5" x2="8" y2="10.5" stroke="currentColor" />
                  </svg>
                {/if}
              </span>
            </div>
          {/each}
        </div>
        <p class="switcher-keys">Next <kbd>⌃Tab</kbd> Back <kbd>⌃⇧Tab</kbd></p>
      </div>
    {/if}
    {#if current}
      <header>
        {#if sidebarHidden}
          <!-- With the sidebar hidden, its Aide marks come here (F14-2). -->
          <button class="tool show" onclick={toggleSidebar} use:tip={aideMarks}>
            Show sidebar <kbd>⌘B</kbd>
            {#if aideNew || aideReview}
              <span class="aide-marks">
                {#if aideNew}<span class="aide-count">{aideNew}</span>{/if}
                {#if aideReview}<span class="aide-review">✓{aideReview}</span>{/if}
              </span>
            {/if}
          </button>
        {/if}
        <div class="summary">
          <h1>
            {current.name}
          </h1>
        </div>
        <div class="tools">
          <button class="tool" onclick={openAddRepositories}>Add repositories <kbd>⇧⌘A</kbd></button>
          <button class="tool" onclick={openRemoveRepositories}>Remove repositories <kbd>⇧⌘⌫</kbd></button>
          <button class="tool danger" onclick={openRemoveWorkspace}>Remove workspace <kbd>⌘⌫</kbd></button>
        </div>
        <!-- Below the buttons, so the list can use the header's full width. -->
        <p class="repos">
          {#each current.workspace.repos as repo (repo.name)}
            {@const state = repoStates[repo.path]}
            <span class="repo" use:tip={state ? describeStatus(state) : undefined}>
              <span>{repo.name}</span>
              <span class="branch">({repo.branch})</span>
              {#if state}
                <span class="git">
                  {#if state.staged}<span class="staged">+{state.staged}</span>{/if}
                  {#if state.modified}<span class="modified">~{state.modified}</span>{/if}
                  {#if state.deleted}<span class="deleted">-{state.deleted}</span>{/if}
                  {#if state.untracked}<span class="untracked">?{state.untracked}</span>{/if}
                  {#if !state.upstream}<span class="unpushed">unpushed</span>{:else}
                    {#if state.ahead}<span class="ahead">↑{state.ahead}</span>{/if}
                    {#if state.behind}<span class="behind">↓{state.behind}</span>{/if}
                  {/if}
                </span>
              {/if}
            </span>
          {/each}
        </p>
      </header>
    {:else}
      <div class="empty">
        <p>No workspaces yet.</p>
        <p>Press <kbd>⌘N</kbd> to create one from your repositories.</p>
        {#if sidebarHidden}<p>Press <kbd>⌘B</kbd> to show the sidebar.</p>{/if}
      </div>
    {/if}
    <!-- Both tab groups are always there, the right one hidden while it is
         empty, so a group's terminals are never removed along with it (F17). -->
    <div class="groups" hidden={!current} bind:this={groupsElement}>
      {#each GROUPS as group (group)}
        {@const tabs = currentTabs?.tabs.filter((tab) => tab.group === group) ?? []}
        {#if group === 1 && tabs.length > 0}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="split"
            use:tip={"Drag to resize (⌥⌘[ ⌥⌘]); double-click for half and half (⌥⌘\\)"}
            onpointerdown={startGroupResize}
            ondblclick={() => saveGroupSplit(GROUP_SPLIT.even)}
          ></div>
        {/if}
        <section
          class="group"
          class:focused={group === focusedGroup}
          hidden={group === 1 && tabs.length === 0}
          style:flex-grow={twoGroups && !zoomed ? (group === 0 ? groupSplit : 1 - groupSplit) : 1}
        >
          <div class="tabrow">
            <div
              class="tabbar"
              role="tablist"
              tabindex="-1"
              aria-label="Tabs{group === 1 ? ' on the right' : ''}"
              data-group={group}
              oncontextmenu={(event) => tabBarContextMenu(event, group)}
            >
              {#each tabs as tab, place (tab.id)}
                {@const drop = carried?.drop?.kind === "place" && carried.drop.group === group ? carried.drop : null}
                <div
                  class="tab"
                  class:shown={tab.id === currentTabs?.shown[group]}
                  class:active={tab.id === currentTabs?.active}
                  class:carried={tab.id === carried?.id}
                  class:drop-before={drop?.before === tab.id}
                  class:drop-after={drop && drop.before === null && place === tabs.length - 1}
                  data-tab={tab.id}
                  role="presentation"
                  onpointerdown={(event) => startTabDrag(event, tab.id)}
                  oncontextmenu={(event) => tabContextMenu(event, tab)}
                >
                  {#if renaming?.id === tab.id}
                    <input
                      class="rename"
                      aria-label="Name of the tab"
                      bind:value={renaming.value}
                      use:selectAll
                      onkeydown={onRenameKey}
                      oninput={onRenameInput}
                      onblur={() => finishRename(!renaming?.problem)}
                      class:invalid={renaming.problem}
                      aria-invalid={renaming.problem ? "true" : undefined}
                      size={Math.max(renaming.value.length, 8)}
                      autocomplete="off"
                      spellcheck="false"
                    />
                  {:else}
                    <button
                      role="tab"
                      aria-selected={tab.id === currentTabs?.shown[group]}
                      use:tip={"Double-click to rename (⇧⌘R)"}
                      onclick={() => activateTab(tab.id)}
                      ondblclick={() => startRename(tab.id)}
                    >
                      <!-- What it runs: an agent or a terminal, as in the recent tabs list (F21-5). -->
                      <span class="tab-kind" class:agent={tab.agent} aria-hidden="true">{tab.agent ? "✱" : ">_"}</span>
                      {#if tab.terminal && workingAgents.has(tab.terminal)}
                        <span class="working" role="img" aria-label="At work"></span>
                      {:else if unreadNotice(tab)}
                        {@const notice = unreadNotice(tab)!}
                        <span class="notice-mark {notice.kind}" aria-label={notice.kind === "input" ? "Needs input" : "Done"}>{notice.kind === "input" ? "●" : "✓"}</span>
                      {/if}
                      {tabLabel(tab)}
                    </button>
                  {/if}
                  <button class="close-tab" aria-label="Close {tabLabel(tab)}" use:tip={"Close (⌘W)"} onclick={() => closeTab(tab.id)}>
                    ×
                  </button>
                </div>
              {/each}
              <!-- Buttons, not tabs: set apart after a divider and drawn as buttons. -->
              <span class="new-tabs">
                <button
                  class="new-tab"
                  use:tip={"New tab (⌘T)"}
                  aria-label="New tab"
                  aria-haspopup="menu"
                  aria-expanded={tabMenu?.group === group}
                  bind:this={newTabButtons[group]}
                  onclick={() => openTabMenu(group)}
                >
                  <span class="plus" aria-hidden="true">+</span> <kbd>⌘T</kbd>
                </button>
              </span>
            </div>
          </div>
          {#if group === 0 && currentTabs && currentTabs.tabs.length === 0}
            <div class="empty">
              <p>No tabs open.</p>
              <p>Press <kbd>⌘T</kbd> to open a tab.</p>
            </div>
          {/if}
          <div class="terminals" hidden={tabs.length === 0} data-group={group} bind:this={hosts[group]}></div>
          {#if dropZone(group)}
            {@const zone = dropZone(group)!}
            <div
              class="drop-zone"
              style:top="{hosts[group]?.offsetTop ?? 0}px"
              style:left="{zone.left}%"
              style:width="{zone.width}%"
            ></div>
          {/if}
        </section>
      {/each}
    </div>
    {#if current && !keyBarHidden}
      <!-- The tab keys that do something right now (F19), from keyHints. -->
      <footer class="keybar" aria-label="Tab keys" use:fitHints>
        {#if zoomed && currentTabs}
          <!-- Which tab fills the window, as nothing else shows it (F28-2). -->
          {@const tab = currentTabs.tabs.find((candidate) => candidate.id === currentTabs?.active)}
          {#if tab}<span class="zoomed-tab">{current?.name} › {tabLabel(tab)}</span>{/if}
        {/if}
        {#each keyHints as hint (hint.label)}
          <span class="hint" data-drop={HINT_DROP[hint.label]}>{hint.label} <kbd>{hint.keys}</kbd></span>
        {/each}
        <!-- A limit near full, at the key bar's end too (F51-4). -->
        {#if usageAlert}<span class="usage-alert {usageAlert.level}">{usageAlert.label} {usageAlert.percent}{usageAlert.left ? ` · ${usageAlert.left}` : ""}</span>{/if}
      </footer>
    {/if}
  </main>
  {#if renaming?.problem && renaming.at}
    <!-- Under the rename input, which the tab bar would clip (F36-2). -->
    <p class="rename-problem" role="alert" style:left="{renaming.at.left}px" style:top="{renaming.at.top}px">
      {renaming.problem}
    </p>
  {/if}
  {#if contextMenu}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="context-menu"
      role="menu"
      tabindex="-1"
      bind:this={contextMenuElement}
      style:left="{contextMenu.left}px"
      style:top="{contextMenu.top}px"
      onmousedown={(event) => event.preventDefault()}
      onmouseleave={() => contextMenu && (contextMenu.highlighted = null)}
    >
      {#each contextMenu.entries as entry, index (index)}
        {#if entry === "separator"}
          <hr class="tab-menu-divider" />
        {:else}
          <button
            role="menuitem"
            class:highlighted={index === contextMenu.highlighted}
            onclick={() => runMenuItem(index)}
            onmousemove={() => contextMenu && (contextMenu.highlighted = index)}
          >
            <span class="tab-menu-label">{entry.text}</span>
            {#if entry.key}<kbd class="context-menu-key">{entry.key}</kbd>{/if}
          </button>
        {/if}
      {/each}
    </div>
  {/if}

  {#if aideShown}
    <!-- Aide over the workspace, dimmed behind, until it has enough to fill the window. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="aide-backdrop" onclick={toggleAide}></div>
    <div class="aide-popup" role="dialog" aria-label="Aide">
      <header class="aide-head">
        <div class="summary"><h1 class="titled">Aide <span class="experimental">Experimental</span></h1></div>
        <!-- Only trouble shows here (F50-11), and the invitation when the key bar is hidden (F50-12). -->
        {#if slackTrouble}
          <p class="aide-trouble {slackTrouble.kind}" use:tip={slackTrouble.title}>
            {slackTrouble.text}
            {#if slackTrouble.inSlack}<button class="tool" onclick={openSlackApps}>Open Slack apps ↗</button>
            {:else if slackTrouble.kind === "user"}<button class="tool" onclick={openSettings}>Fix in Settings <kbd>⌘,</kbd></button>{/if}
          </p>
        {:else if slackInvite && keyBarHidden}
          <p class="aide-trouble invite">{slackInvite} · <button class="tool" onclick={openSettings}>Set up in Settings <kbd>⌘,</kbd></button></p>
        {/if}
      </header>
      <div class="aide-body">
      <section class="aide" aria-label="Aide" onscroll={nearEnd}>
        <!-- Three sections (F50-10): what needs the user, done work to look at, and what is dealt with. -->
        {#snippet aideRow(row: Row, index: number, section: "needs" | "review" | "earlier")}
          {@const item = row.item}
          <li>
            <button
              class="aide-row {row.state}"
              class:waiting={section === "needs"}
              class:highlighted={index === Math.min(aideFocus, aideRows.length - 1)}
              onclick={() => (aideFocus = index)}
              ondblclick={() => openAideItem(item)}
            >
              <span class="aide-glyph {item.source}" aria-label={SOURCES[item.source].name}>{SOURCES[item.source].glyph}</span>
              <span class="aide-where">
                {#if item.source === "agent"}
                  {entries.find((entry) => entry.cwd === item.workspace)?.name ?? item.workspace} · {item.tab}
                {:else if item.source === "slack"}
                  {slackWhere(item)}
                {/if}
                {#if row.older.length}<span class="aide-more">+{row.older.length}</span>{/if}
              </span>
              <span class="aide-time">
                {#if aideSent[row.key]}<span class="aide-commented" aria-label="Sent to an agent">→</span>{/if}
                {#if aideComments[row.key]}<span class="aide-commented" aria-label="Commented">✎</span>{/if}
                {#if section === "needs"}<span class="aide-waited">waiting {rowTime(item.at, now)}</span>{:else}{rowTime(item.at, now)}{/if}
              </span>
              <span class="aide-summary">
                {#if item.source === "agent"}
                  {item.detail ?? (item.kind === "input" ? "Needs input" : "Done")}
                {:else if item.source === "slack"}
                  {item.text}
                {/if}
              </span>
            </button>
          </li>
        {/snippet}
        {#if aideRows.length}
          <!-- Each section a block, so its label sticks at the top while it scrolls and the next pushes it up. -->
          <section class="aide-group">
            <p class="aide-section">Needs you <b>{aideSections.needsYou.length}</b></p>
            {#if aideSections.needsYou.length}
              <ul class="aide-feed">
                {#each aideSections.needsYou as row, index (row.key)}{@render aideRow(row, index, "needs")}{/each}
              </ul>
            {:else}
              <p class="aide-nothing">Nothing waiting.</p>
            {/if}
          </section>
          {#if aideSections.toReview.length}
            <section class="aide-group">
              <p class="aide-section">To review <b>{aideSections.toReview.length}</b></p>
              <ul class="aide-feed">
                {#each aideSections.toReview as row, index (row.key)}{@render aideRow(row, aideSections.needsYou.length + index, "review")}{/each}
              </ul>
            </section>
          {/if}
          {#each earlierDays as day (day.label)}
            <section class="aide-group">
              <p class="aide-section">Earlier · {day.label}</p>
              <ul class="aide-feed">
                {#each day.rows as { row, index } (row.key)}{@render aideRow(row, index, "earlier")}{/each}
              </ul>
            </section>
          {/each}
          {#if historyEnd.notices && historyEnd.slack}<p class="aide-end">That is everything.</p>{/if}
        {:else}
          <p class="aide-empty">Nothing yet. Agents' reports show here as they come.</p>
        {/if}
      </section>
      <!-- The highlighted item whole, as a notification's popup shows it (F47-12). -->
      {#if focusedRow}
        {@const row = focusedRow}
        {@const item = row.item}
        <!-- Text with what can be copied in it marked (F55). -->
        {#snippet copyText(text: string)}{#each copyParts(text) as part, index (index)}{#if part.url}<a class="short-link" href={part.copy} data-copy={part.copy} data-kind={part.kind} data-url="" data-tip={shortUrl(part.text) !== part.text.replace(/^https?:\/\//, "") ? part.text : undefined}>{shortUrl(part.text)}</a>{:else if part.copy !== undefined}<span class="copyable" data-copy={part.copy} data-kind={part.kind}>{part.text}</span>{:else}{part.text}{/if}{/each}{/snippet}
        <!-- Clicks reach it from its links, which take the keyboard themselves. -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <aside class="aide-preview" aria-label="Preview" use:tipsWithin onclick={openPreviewLink} oncontextmenu={previewMenu} oncopy={() => noteCopy("Selection", middleCut(window.getSelection()?.toString().replace(/\s+/g, " ").trim() ?? ""))}>
          <div class="notice-popup-head">
            <!-- Open by mouse without a double-click, as ↵ does. -->
            {#if item.source === "agent"}
              <!-- Copying with what opens, opening last (F55-2). -->
              <span class="aide-open-buttons">
                <button class="tool aide-open" onclick={() => openAideItem(item)}>Open tab <kbd>↵</kbd></button>
                <button class="tool" onclick={startCopyHints}>Copy… <kbd>Y</kbd></button>
              </span>
              <span class="notice-popup-where">{entries.find((entry) => entry.cwd === item.workspace)?.name ?? item.workspace} · {item.tab}</span>
              <span class="notice-popup-kind">{SOURCES.agent.glyph} {SOURCES.agent.name} · {item.kind === "input" ? "Needs input" : "Done"} · {aideTime(item.at)} · {row.state === "resolved" ? "dealt with" : row.state}</span>
            {:else if item.source === "slack"}
              <span class="aide-open-buttons">
                <button class="tool aide-open" onclick={() => openAideItem(item)} disabled={!item.link}>Open in browser <kbd>↵</kbd></button>
                <button class="tool" onclick={startCopyHints}>Copy… <kbd>Y</kbd></button>
              </span>
              <span class="notice-popup-where">{slackWhere(item)}</span>
              <span class="notice-popup-kind">{SOURCES.slack.glyph} {SOURCES.slack.name} · {item.why} · {aideTime(item.at)} · {row.state === "resolved" ? "dealt with" : row.state}</span>
            {/if}
          </div>
          <!-- What the item has besides its text, while labeled (F55). -->
          {#if copyHints}
            <p class="aide-copy-extras">
              {#if item.source === "agent"}
                <span>Path <span class="copyable" data-copy={item.workspace} data-kind="workspace path">{item.workspace}</span></span>
                {#each branchesOf(item.workspace) as branch (branch)}<span>Branch <span class="copyable" data-copy={branch} data-kind="branch">{branch}</span></span>{/each}
              {:else if item.source === "slack" && item.link}
                <span>Link <a href={item.link} data-copy={item.link} data-kind="Slack link" data-url="">{item.link}</a></span>
              {/if}
            </p>
          {/if}
          {#if item.source === "agent"}
            <!-- Rendered from Markdown and sanitized (F47-12). -->
            <div class="notice-popup-text">{@html markCopyable(renderMarkdown(agentText(item)))}</div>
            <!-- The same tab's earlier done reports, folded. -->
            {#if row.older.length}
              <details class="aide-older">
                <summary>{row.older.length} earlier from this tab</summary>
                {#each row.older as older (older.at)}
                  {#if older.source === "agent"}<p><span class="aide-older-time">{rowTime(older.at, now)}</span> {older.detail ?? "Done"}</p>{/if}
                {/each}
              </details>
            {/if}
          {:else if item.source === "slack"}
            {@const key = itemKey(item)}
            {@const known = slackContexts[key]}
            {@const work = summaryWork[key]}
            {@const summary = summaries[key]}
            {@const since = newSince(key)}
            <!-- A summary made on S, above what it sums up (F54-3). -->
            {#if work?.working}
              <div class="aide-digest"><p class="aide-digest-label"><span class="working"></span> Summarizing…</p></div>
            {:else if work?.error}
              <div class="aide-digest">
                <p class="aide-digest-label"><button class="link-button" onclick={() => summarize(item)}>Try again <kbd>S</kbd></button></p>
                <p class="aide-digest-failed">Couldn't summarize: {work.error.replace(/\.$/, "")}.</p>
              </div>
            {:else if summary}
              <div class="aide-digest">
                <p class="aide-digest-label">
                  Summary by Claude · {aideTime(summary.at)}{#if since} · {since} new {since === 1 ? "reply" : "replies"} since · <button class="tool" onclick={() => summarize(item)}>Update <kbd>S</kbd></button>{/if}
                </p>
                <div class="aide-digest-text">
                  {#each summary.text.split("\n").filter((line) => line.trim()) as line, index (index)}<p>{@render copyText(line)}</p>{/each}
                </div>
              </div>
            {/if}
            <!-- The thread, or what came before, the message in its place (F54-1, F54-2). -->
            {#if known?.context && known.context.lines.some((line) => line.ts === item.ts)}
              {@const context = known.context}
              {@const open = !!threadOpen[key]}
              <div class="aide-context">
                <p class="aide-context-head">
                  <span>{context.thread ? `Thread · ${context.total} messages` : item.place ? `Earlier in #${item.place}` : `Earlier with ${item.from}`}</span>
                  <button class="tool aide-summarize" class:lit={context.thread && context.total >= LONG_THREAD} onclick={() => summarize(item)}>{since ? "Update" : "Summarize"} <kbd>S</kbd></button>
                </p>
                {#each contextRows(context, item.ts, open) as row, index (index)}
                  {#if "more" in row}
                    <p class="aide-context-more">· {row.more} more <button class="tool" onclick={() => toggleThread(key)}>Thread <kbd>T</kbd></button></p>
                  {:else}
                    <div class="aide-context-line" class:item={row.item} class:you={row.line.you} class:open>
                      <span class="who">{row.item ? "▸ " : ""}{row.line.you ? "You" : row.line.from}</span>
                      <span class="when">{contextTime(row.line.ts)}</span>
                      <span class="what">{@render copyText(row.item || open ? row.line.text : row.line.text.split("\n")[0])}</span>
                    </div>
                  {/if}
                {/each}
                {#if open && foldsThread(item)}<p class="aide-context-more"><button class="tool" onclick={() => toggleThread(key)}>Fold thread <kbd>T</kbd></button></p>{/if}
              </div>
            {:else}
              <!-- What the message says, as written, until its context comes. -->
              <div class="notice-popup-text aide-slack-text">{@render copyText(item.text)}</div>
              {#if known?.loading && !known.context}<p class="aide-context-head">Loading thread…</p>
              {:else if known?.failed}<p class="aide-context-head">Couldn't load the thread.</p>{/if}
            {/if}
          {/if}
          <!-- What was sent to an agent, and the box to send it (F53). -->
          {#if aideSent[itemKey(item)]}
            {@const sent = aideSent[itemKey(item)]}
            <p class="aide-sent">
              Sent to <button class="link-button" onclick={() => goToSent(sent.key)}>{sent.label}</button> · {aideTime(sent.at)}
            </p>
            <details class="aide-sent-text"><summary>What was sent</summary><pre>{sent.text}</pre></details>
          {/if}
          {#if sending?.key === itemKey(item)}
            {@const targets = targetsFor(item)}
            {@const target = targets[sending.target]}
            {@const blocked = sendBlock(target, item)}
            <div class="aide-send" tabindex="-1">
              {#if item.source === "slack"}
                <p class="aide-send-label">Send to</p>
                <ul class="aide-targets" class:focused={sending.onList}>
                  {#each targets as each, index (each.key)}
                    {@const busy = sendBlock(each, item) !== null}
                    <li>
                      <button class:chosen={index === sending.target} class:busy tabindex="-1" onclick={() => sending && ((sending.target = index), (sendError = ""))}
                        >{each.label}{#if workingAgents.has(each.key)}<span class="aide-target-state"> · at work</span>{:else if busy}<span class="aide-target-state"> · busy</span>{/if}</button
                      >
                    </li>
                  {:else}
                    <li class="aide-send-none">No agent tab is open.</li>
                  {/each}
                </ul>
              {:else}
                <p class="aide-send-label">Send to {target?.label ?? "its agent"}</p>
              {/if}
              <textarea
                class="aide-comment-input"
                rows="3"
                placeholder="What should the agent do?"
                bind:value={sending.text}
                bind:this={sendInput}
                oninput={() => (sendError = "")}
              ></textarea>
              {#if sendError || blocked}<p class="aide-send-error">{sendError || blocked}</p>{/if}
              {#if !sentOnce}<p class="aide-comment-keys">Sending types it into the agent's prompt and submits it; stop it there with esc.</p>{/if}
              <p class="aide-comment-keys">
                Send <kbd>⌘↵</kbd>{#if item.source === "slack"}&ensp;·&ensp;Send and mark done <kbd>⇧⌘↵</kbd>&ensp;·&ensp;Target <kbd>Tab</kbd> <kbd>↑↓</kbd>{/if}&ensp;·&ensp;Close <kbd>esc</kbd>
              </p>
            </div>
          {/if}
          <!-- The thread's workspace: its proposal, made and sent to (F56). -->
          {#if item.source === "slack"}
            {@const thread = threadOf(item)}
            {@const made = threadWorkspace(thread)}
            {@const step = workspaceStep?.thread === thread ? workspaceStep : null}
            {@const draft = workspaceDrafts[thread]}
            {@const work = proposing[thread]}
            <!-- Approved: the values as text, under the steps (F56-3). -->
            {@const approved = !!step && !(step.phase === 0 && step.error)}
            {#if made && !step && !aideSent[itemKey(item)] && item.at > (threadWorkspaces[thread]?.at ?? Infinity)}
              {@const target = agentTargets().find((each) => each.key === made.terminal)}
              <!-- A reply waiting to go to the thread's agent, and why (F56-5). -->
              <p class="aide-sent">{target ? `Goes to ${target.label} once it is free${sendBlock(target, undefined) ? `: ${sendBlock(target, undefined)}` : ""}` : `Not sent: ${made.entry.name}'s agent tab was closed.`}</p>
            {:else if made && !step}
              {#if made.created && aideSent[itemKey(item)]?.label.startsWith(`${made.entry.name} · `)}
                <p class="aide-workspace-made">Created {made.entry.name} · {made.repos.join(", ")} · <span class="mono">{made.branch}</span></p>
              {:else}
                <p class="aide-sent">This thread's workspace: <button class="link-button" onclick={() => goToSent(made.terminal)}>{made.entry.name}</button> · Send to agent <kbd>W</kbd></p>
              {/if}
            {:else if workspaceBox === thread && work?.working}
              <p class="aide-send-label"><span class="working"></span> Proposing a workspace…</p>
            {:else if workspaceBox === thread && draft}
              <div class="aide-workspace" tabindex="-1">
                {#if approved && step}
                  {@const stalled = step.phase === 2 && !!step.error}
                  <p class="aide-send-label aide-workspace-title">{stalled ? "Workspace created; nothing sent" : step.error ? "Workspace created; stopped" : "Creating workspace…"}</p>
                  <div class="aide-workspace-steps">
                    {#each [`Create ${draft.name}`, "Open Claude Code", "Send"] as label, index (index)}
                      {@const doneLabel = [`Created ${draft.name}`, "Opened Claude Code", "Sent"][index]}
                      {#if index < step.phase}<p class="done">✓ {doneLabel}</p>
                      {:else if index === step.phase && step.error}<p class="failed">✗ {step.error}</p>
                      {:else if index === step.phase}<p class="now"><span class="working"></span> {["Creating", "Opening Claude Code", "Sending"][index]}{index === 0 ? ` ${draft.name}` : ""}…</p>
                      {:else}<p class="later">{label}</p>{/if}
                    {/each}
                  </div>
                  <dl class="aide-workspace-values">
                    <dt>Name</dt><dd class="strong">{draft.name}</dd>
                    <dt>Branch</dt><dd class="mono">{draft.branch}</dd>
                    <dt>Repos</dt><dd>{draft.repos.map((path) => path.split("/").pop()).join(", ")}</dd>
                    {#if draft.why}<dt>Why</dt><dd>{draft.why}</dd>{/if}
                    <dt>Sends</dt>
                    <dd>
                      {#if stalled}
                        <textarea class="aide-comment-input" rows="4" bind:value={draft.instruction}></textarea>
                      {:else}
                        <span class="aide-workspace-instruction" class:open={instructionOpen}>{draft.instruction}</span>
                        {#if draft.instruction.split("\n").length > 2 || draft.instruction.length > 160}<button class="link-button" onclick={() => (instructionOpen = !instructionOpen)}>{instructionOpen ? "Show less" : "Show all"}</button>{/if}
                      {/if}
                    </dd>
                  </dl>
                  {#if stalled && made}
                    <p class="aide-comment-keys"><button class="link-button" onclick={() => sendAgain(item)}>Send again <kbd>⌘↵</kbd></button>&ensp;·&ensp;<button class="link-button" onclick={() => goToSent(made.terminal)}>Go to workspace</button>&ensp;·&ensp;Close <kbd>esc</kbd></p>
                  {:else}
                    <p class="aide-comment-keys">Close <kbd>esc</kbd> — it goes on</p>
                  {/if}
                {:else}
                  <p class="aide-send-label aide-workspace-title">New workspace from this message</p>
                  {#if step?.error}<p class="aide-send-error">✗ {step.error}</p>{/if}
                  {#if work?.error}<p class="aide-send-error">Couldn't propose a workspace: {work.error.replace(/\.$/, "")}. Fill it in, or propose again with ⌘R.</p>{/if}
                  {#if draft.why}<p class="aide-workspace-why">{draft.why}</p>{/if}
                  <label class="aide-workspace-field"><span>Name</span><input bind:value={draft.name} oninput={() => (workspaceError = "")} spellcheck="false" autocomplete="off" /></label>
                  <label class="aide-workspace-field"><span>Branch</span><input class="mono" bind:value={draft.branch} oninput={() => (workspaceError = "")} spellcheck="false" autocomplete="off" /></label>
                  <div class="aide-workspace-field">
                    <span>Repos</span>
                    <span class="aide-workspace-repos">
                      {#each repoChoices.length ? repoChoices : draft.repos.map((path) => ({ name: path.split("/").pop() ?? path, path })) as choice (choice.path)}
                        <label><input type="checkbox" checked={draft.repos.includes(choice.path)} onchange={(event) => (draft.repos = event.currentTarget.checked ? [...draft.repos, choice.path] : draft.repos.filter((path) => path !== choice.path))} /> {choice.name}</label>
                      {/each}
                    </span>
                  </div>
                  {#each draft.notes as note (note)}<p class="aide-comment-keys">{note}</p>{/each}
                  <p class="aide-send-label">Sends the message and its thread, then:</p>
                  <textarea class="aide-comment-input" rows="5" bind:value={draft.instruction} placeholder="What should the agent do?"></textarea>
                  {#if workspaceError}<p class="aide-send-error">{workspaceError}</p>{/if}
                  <p class="aide-comment-keys">Create and send <kbd>⌘↵</kbd>&ensp;·&ensp;Propose again <kbd>⌘R</kbd>&ensp;·&ensp;Next field <kbd>Tab</kbd>&ensp;·&ensp;Close <kbd>esc</kbd></p>
                {/if}
              </div>
            {/if}
          {/if}
          <!-- The user's own comment, in Markdown. -->
          {#if commenting?.key === itemKey(item)}
            <textarea
              class="aide-comment-input"
              rows="4"
              placeholder="Comment in Markdown"
              bind:value={commenting.text}
              bind:this={commentInput}
            ></textarea>
            <p class="aide-comment-keys">Keep <kbd>⌘↵</kbd></p>
          {:else}
            {#if aideComments[itemKey(item)]}
              <div class="aide-comment notice-popup-text">{@html renderMarkdown(aideComments[itemKey(item)])}</div>
            {/if}
            <span class="aide-item-actions">
              <button class="tool aide-comment-button" onclick={startComment}>{aideComments[itemKey(item)] ? "Edit comment" : "Comment"} <kbd>C</kbd></button>
              {#if sending?.key !== itemKey(item)}<button class="tool aide-comment-button" onclick={startSend}>Send to agent <kbd>A</kbd></button>{/if}
              {#if item.source === "slack" && !threadWorkspace(threadOf(item)) && workspaceBox !== threadOf(item)}<button class="tool aide-comment-button" onclick={() => proposeWorkspace(item)}>Propose workspace <kbd>W</kbd></button>{/if}
            </span>
          {/if}
        </aside>
      {/if}
      </div>
      <!-- What was copied, for a moment, above the key bar (F55-3). -->
      {#if copyNote}<div class="aide-copy-note" class:dim={copyNote.dim} role="status" transition:fade={{ duration: 120 }}>{#if copyNote.dim}{copyNote.what}{:else}Copied {copyNote.what} <span class="aide-copy-value">{copyNote.value}</span>{/if}</div>{/if}
      {#if !keyBarHidden}
        <footer class="keybar aide-keybar" aria-label="Aide keys" use:fitHints>
          {#if copyHints}
            <span class="hint">Copy <kbd>1–9</kbd> <kbd>a–z</kbd></span>
            <span class="hint">Scroll <kbd>⇧↑↓</kbd></span>
            <span class="hint">Cancel <kbd>esc</kbd></span>
          {:else}
          <!-- Only keys the preview does not show; what does not fit goes whole, `data-drop` first (F50-9). -->
          <span class="hint">Move <kbd>↑↓</kbd></span>
          <span class="hint" data-drop="3">Page <kbd>⌥⇧↑↓</kbd></span>
          <span class="hint" data-drop="2">Section <kbd>⌥↑↓</kbd></span>
          <span class="hint">{focusedRow?.state === "resolved" ? "Reopen" : "Done"} <kbd>{focusedRow?.state === "resolved" ? "U" : "E"}</kbd></span>
          <span class="hint" data-drop="1">Scroll preview <kbd>⇧↑↓</kbd></span>
          {/if}
          <!-- Kept at the bar's end, where it stays while the items scroll (F50-12). -->
          {#if slackInvite}<span class="aide-invite">{slackInvite} · <button class="tool" onclick={openSettings}>Set up in Settings <kbd>⌘,</kbd></button></span>{/if}
        </footer>
      {/if}
    </div>
  {/if}
  {#if popupRow?.notice && !aideShown}
    {@const notice = popupRow.notice}
    <div
      class="notice-popup"
      role="tooltip"
      style:left="{popupLeft}px"
      style:top="{popupTop}px"
      style:max-width="calc(100vw - {popupLeft}px - 16px)"
      style:max-height="calc(100vh - {popupTop}px - 12px)"
      onmouseenter={() => clearTimeout(unpointing)}
      onmouseleave={() => pointNotice(null)}
    >
      <div class="notice-popup-head">
        <span class="notice-popup-where">{popupRow.entry.name} · {noticeTabName(popupRow.entry, notice)}</span>
        <span class="notice-mark {notice.kind}" class:read={notice.read}>{notice.kind === "input" ? "●" : "✓"}</span>
        <span class="notice-popup-kind">{notice.kind === "input" ? "Needs input" : "Done"} · {ago(notice.at, now)}</span>
      </div>
      <!-- Rendered from Markdown and sanitized (F47-12). -->
      <div class="notice-popup-text">{@html renderMarkdown(notice.text ?? notice.detail ?? "")}</div>
    </div>
  {/if}
  {#if tabMenu}
    <div class="tab-menu" role="menu" aria-label="New tab" style:left="{tabMenu.left}px" style:top="{tabMenu.top}px">
      {#each tabKinds as kind, index (kind.repo ? `repo:${kind.label}` : (kind.agent?.id ?? "terminal"))}
        {#if index > 0 && !kind.repo && tabKinds[index - 1].repo}
          <hr class="tab-menu-divider" />
        {/if}
        <button
          role="menuitem"
          class:highlighted={index === tabMenu.highlighted}
          onclick={() => pickTab(index)}
          onmousemove={() => tabMenu && (tabMenu.highlighted = index)}
        >
          <span class="tab-menu-label">{kind.label}</span>
          <span class="tab-menu-kind">{kind.kind}</span>
          <kbd>{index + 1}</kbd>
        </button>
      {/each}
      <p class="tab-menu-keys">Move <kbd>↑↓</kbd> Open <kbd>↵</kbd></p>
    </div>
  {/if}
</div>

<!-- Settings over the whole window (F52). -->
{#if settingsShown}
  <Settings bind:this={settingsPanel} onClose={closeSettings} />
{/if}

{#if dialog?.kind === "new"}
  <NewWorkspace onCreate={create} onCancel={closeDialog} />
{:else if dialog?.kind === "add"}
  {@const workspace = dialog.workspace}
  <AddRepositories
    {workspace}
    home={dialog.home}
    onAdd={(repos, branch) => add(workspace, repos, branch)}
    onCancel={closeDialog}
  />
{:else if dialog?.kind === "remove-repos"}
  {@const workspace = dialog.workspace}
  <RemoveRepositories
    {workspace}
    uncommitted={dialog.uncommitted}
    onRemove={(repos, force) => removeRepos(workspace, repos, force)}
    onCancel={closeDialog}
  />
{:else if dialog?.kind === "remove"}
  {@const workspace = dialog.workspace}
  <RemoveWorkspace
    {workspace}
    uncommitted={dialog.uncommitted}
    onRemove={(force) => remove(workspace, force)}
    onCancel={closeDialog}
  />
{:else if dialog?.kind === "quit"}
  <QuitDialog running={dialog.running} onQuit={quit} onCancel={cancelQuit} />
{/if}

<style>
  .app {
    position: fixed;
    inset: 0;
    display: flex;
    /* The app's labels are not text to select: a right-click would select
       the word under it, as WebKit does. Terminals select on their own, and
       text fields and error messages, which may hold output to copy, stay
       selectable. */
    -webkit-user-select: none;
    user-select: none;
  }

  .app :global(input),
  .app :global(textarea),
  .app :global(.error) {
    -webkit-user-select: text;
    user-select: text;
  }

  /* An Aide item's preview is text to read and copy with ⌘C; its buttons
     and keys are not. */
  .app :global(.aide-preview) {
    -webkit-user-select: text;
    user-select: text;
  }

  .app :global(.aide-preview button),
  .app :global(.aide-preview kbd) {
    -webkit-user-select: none;
    user-select: none;
  }

  /* What can be copied whole: a dotted line under it only (F55). */
  .app :global(.aide-preview .copyable),
  .app :global(.aide-preview code[data-copy]) {
    text-decoration: underline dotted var(--line-strong) 1px;
    text-underline-offset: 3px;
    cursor: copy;
  }

  /* Labeled, its label in front of it, so it covers no text. */
  .app :global(.aide-preview [data-hint]) {
    border-radius: 2px;
    background: var(--accent-bg);
  }

  .app :global(.aide-preview [data-hint])::before {
    content: attr(data-hint);
    display: inline-block;
    margin-right: 4px;
    vertical-align: 1px;
    padding: 0 3px;
    border-radius: 3px;
    background: var(--fg-strong);
    color: var(--bg-0);
    font: 600 10px/14px Menlo, monospace;
    text-decoration: none;
    -webkit-user-select: none;
    user-select: none;
  }

  .app :global(.aide-preview .copy-flash) {
    border-radius: 2px;
    background: var(--accent-bg);
  }

  /* A zoomed tab's terminal fills the window (F28): everything around it,
     and the other group, is hidden, but for the key bar's way back. */
  .app.zoomed nav,
  .app.zoomed .resizer,
  .app.zoomed header,
  .app.zoomed .tabrow,
  .app.zoomed .split,
  .app.zoomed .group:not(.focused) {
    display: none;
  }

  /* The UI's size (F32). WebKit's zoom scales positions too, so floating
     boxes zoom their content, not themselves; terminals are never zoomed. */
  nav,
  header,
  .tabrow,
  .keybar,
  main > .empty,
  .group > .empty,
  .switcher > *,
  .aide > *,
  .aide-preview > *,
  .tab-menu > *,
  .notice-popup > *,
  .context-menu > * {
    zoom: var(--ui-zoom, 1);
  }

  /* One line of keys along the bottom (F19): keys bright, what they do dim. */
  .keybar {
    flex-shrink: 0;
    display: flex;
    /* A fixed height: keys in another face would grow the line otherwise,
       and the sidebar's usage band matches it (F51-3). */
    box-sizing: border-box;
    height: 32px;
    align-items: center;
    gap: 16px;
    /* The text 9 pixels above the window's edge, clear of its rounded corners. */
    padding: 6px 20px 9px;
    border-top: 1px solid var(--line);
    font-size: 11px;
    line-height: 16px;
    color: var(--fg-dim);
    white-space: nowrap;
    /* Hints give way whole when it is narrow (fitHints, F19-2); what still
       does not fit scrolls sideways, without a scroll bar. */
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }

  .keybar .zoomed-tab {
    flex-shrink: 0;
    color: var(--fg-strong);
  }

  .keybar .hint {
    flex-shrink: 0;
    padding: 0 8px;
  }

  /* Aide's few keys sit together from the left (F50-9). */
  .aide-keybar {
    gap: 14px;
  }

  .aide-keybar .hint {
    padding: 0;
  }

  nav {
    /* The usage rows adapt to the sidebar's width (F51-3). */
    container: sidebar / inline-size;
    flex: 0 0 auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 14px 8px;
    border-right: 1px solid var(--line);
    box-sizing: border-box;
    overflow-y: auto;
  }

  /* A strip over the sidebar's border that drags it. */
  .resizer {
    flex: 0 0 6px;
    margin: 0 -3px;
    position: relative;
    z-index: 1;
    cursor: col-resize;
  }

  /* The border it lies over brightens, staying one pixel wide, when the
     pointer is on it and while it is dragged. */
  .resizer::after,
  .split::after {
    content: "";
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: transparent;
    transition: background 0.1s;
  }

  .resizer::after {
    left: 2px;
  }

  .split::after {
    left: 3px;
  }

  .resizer:hover::after,
  .resizer:global(.dragging)::after,
  .split:hover::after,
  .split:global(.dragging)::after {
    background: var(--fg-mid);
  }

  /* Carrying a tab (F46). */
  :global(body.carrying),
  :global(body.carrying *) {
    cursor: grabbing !important;
    user-select: none;
  }

  .tab.carried {
    opacity: 0.4;
  }

  /* Where a carried tab would go: a line before or after a tab. */
  .tab.drop-before::before,
  .tab.drop-after::after {
    content: "";
    position: absolute;
    top: 5px;
    bottom: 5px;
    width: 2px;
    background: var(--accent-soft);
  }

  .tab.drop-before::before {
    left: -2px;
  }

  .tab.drop-after::after {
    right: -2px;
  }

  .drop-zone {
    position: absolute;
    bottom: 0;
    z-index: 3;
    background: rgba(138, 180, 248, 0.12);
    outline: 1px solid var(--accent-soft);
    outline-offset: -1px;
    pointer-events: none;
  }

  :global(body.resizing) {
    cursor: col-resize;
    user-select: none;
  }

  .brand {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 22px;
    padding: 0 0 0 8px;
    font-weight: 600;
  }

  .brand-keys {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  /* A shortcut with its name: "Hide ⌘B". The keys read as keys next to a word. */
  .key-hint {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 4px;
    font-size: 11px;
    font-weight: normal;
    line-height: 16px;
    color: var(--fg-dim);
    white-space: nowrap;
    cursor: default;
  }

  /* Lined up with the names above it; .key-hint's padding would win otherwise. */
  .key-hint.nav-keys {
    margin: -12px 0 0;
    padding-left: 8px;
  }

  /* Where the sidebar toggles sit; how they look is the system's (.tool). */
  .brand .hide {
    font-weight: normal;
  }

  header .show {
    margin: -4px 0 0 -8px;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  button:hover {
    background: var(--hover, var(--bg-2));
  }

  /* A button the keyboard reached, as by Tab, shows it (the app's own
     highlights mark where its keys act; this marks the DOM focus). */
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  button:disabled:hover {
    background: transparent;
  }

  /* Where the user is: a ground clearly apart from the hover's, and the
     name bright and a little heavier. */
  button.selected {
    background: var(--bg-3);
    color: #ffffff;
    font-weight: 500;
  }

  /* The keyboard's place, in the focused tab's language (F7-10): a blue
     edge on a blue-tinted ground, clear on any of the dark grounds. */
  button.highlighted {
    background: var(--accent-bg);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  /* Agent notifications (F47-3): a card each under their workspace, tinted
     with its kind's color while unread, with no bar (F47-10). */
  li:has(.notice) {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-bottom: 4px;
  }

  .notice {
    display: flex;
    align-items: flex-start;
    margin-left: 10px;
    border-radius: 5px;
    background: var(--bg-1);
  }

  /* Needing input is what most needs the user: a warmer tint than done's,
     and its tab's name heavier (no bar, F47-10). */
  .notice.input:not(.read) {
    background: #2a2414;
  }

  .notice.input:not(.read) .notice-tab {
    font-weight: 600;
  }

  .notice.done:not(.read) {
    background: var(--accent-bg);
  }

  /* The keyboard's highlight frames the card on its edge, as an entry's. */
  .notice.highlighted {
    background: var(--accent-bg);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  /* Pointing lights the whole card, its × too, not only the part pointed at. */
  .notice button:hover {
    background: transparent;
  }

  .notice:hover {
    background: var(--bg-2);
  }

  .notice.input:not(.read):hover {
    background: #332c18;
  }

  .notice.done:not(.read):hover {
    background: var(--accent-bg);
  }


  .notice .notice-open {
    flex: 1;
    min-width: 0;
    flex-direction: column;
    align-items: stretch;
    gap: 2px;
    padding: 5px 8px 6px 8px;
    border-radius: 0;
    font-size: 12px;
    color: var(--fg-mid);
  }

  .notice-line {
    display: flex;
    align-items: baseline;
    gap: 5px;
    min-width: 0;
  }

  .notice-tab {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .notice:not(.read) .notice-tab {
    color: var(--fg-strong);
  }

  .notice-ago {
    flex-shrink: 0;
    color: var(--fg-dim);
    font-size: 11px;
  }

  /* The kind in its color, then what it is about, on up to two lines (F47-9). */
  .notice-about {
    flex: 1;
    min-width: 0;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    font-size: 11px;
    line-height: 1.35;
    color: var(--fg-mid);
    white-space: normal;
    text-align: left;
    overflow-wrap: anywhere;
  }

  /* Seen, the card loses its tint and weight but stays as bright: the
     agent still waits (F47-3). */
  /* Pointed at or highlighted, read or not, its text brightens (F47-5). */
  .notice:hover .notice-tab,
  .notice.highlighted .notice-tab {
    color: var(--fg-strong);
  }

  .notice:hover .notice-about,
  .notice.highlighted .notice-about,
  .notice:hover .notice-ago,
  .notice.highlighted .notice-ago {
    color: var(--fg);
  }

  /* A highlighted notification whole, beside the sidebar (F47-12). */
  .notice-popup {
    position: fixed;
    z-index: 5;
    display: flex;
    flex-direction: column;
    width: 440px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--bg-1);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
  }

  .notice-popup-head {
    display: flex;
    align-items: baseline;
    gap: 6px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--line);
    font-size: 12px;
  }

  .notice-popup-where {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--fg-strong);
  }

  .notice-popup-kind {
    flex-shrink: 0;
    color: var(--fg-mid);
    font-size: 11px;
  }

  .notice-popup-text {
    margin-top: 8px;
    min-height: 0;
    overflow: auto;
    font-size: 12px;
    line-height: 1.5;
    color: var(--fg);
    overflow-wrap: anywhere;
  }

  .notice-popup-text :global(:is(p, ul, ol, pre, table, blockquote)) {
    margin: 0 0 8px;
  }

  .notice-popup-text :global(:last-child) {
    margin-bottom: 0;
  }

  .notice-popup-text :global(:is(h1, h2, h3, h4)) {
    margin: 10px 0 6px;
    font-size: 13px;
    color: var(--fg-strong);
  }

  .notice-popup-text :global(:is(ul, ol)) {
    padding-left: 18px;
  }

  .notice-popup-text :global(code) {
    padding: 1px 4px;
    border-radius: 3px;
    background: var(--bg-2);
    font: 11px Menlo, monospace;
  }

  .notice-popup-text :global(pre) {
    padding: 8px;
    border-radius: 5px;
    background: var(--bg-0);
    overflow-x: auto;
  }

  .notice-popup-text :global(pre code) {
    padding: 0;
    background: none;
  }

  .notice-popup-text :global(table) {
    border-collapse: collapse;
  }

  .notice-popup-text :global(:is(th, td)) {
    padding: 2px 8px;
    border: 1px solid var(--line);
  }

  .notice-popup-text :global(blockquote) {
    padding-left: 8px;
    border-left: 2px solid var(--line-strong);
    color: var(--fg-mid);
  }

  /* Shown, not followed: the popup is no place to leave Quas from. */
  .notice-popup-text :global(a) {
    color: var(--accent-soft);
    pointer-events: none;
  }

  /* Done work not yet seen in a workspace: a small blue dot; Aide counts it. */
  .review-dot {
    flex-shrink: 0;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent-soft);
  }

  .notice-mark.read {
    color: var(--fg-dim);
  }

  .notice-mark {
    flex-shrink: 0;
    width: 12px;
    font-size: 11px;
    text-align: center;
  }

  /* Spaced by the tab's gap, with its kind before them. */
  .tab .notice-mark {
    width: auto;
  }

  /* An agent at work (F48): a small spinning ring. */
  .working {
    flex-shrink: 0;
    display: inline-block;
    width: 8px;
    height: 8px;
    border: 1.5px solid var(--fg-mid);
    border-top-color: transparent;
    border-radius: 50%;
    animation: working 0.9s linear infinite;
  }

  .tab .working {
    vertical-align: -1px;
  }

  @keyframes working {
    to {
      transform: rotate(360deg);
    }
  }

  .notice-mark.input {
    color: var(--amber);
  }

  .notice-mark.done {
    color: var(--accent-soft);
  }

  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Tool buttons, what a key does and the key (F33-8): the header's, New
     workspace, Aide's. One look wherever they are; the hover is a step
     lighter than the ground they sit on (--hover). */
  .tool {
    width: auto;
    /* The keycap, its line round it, centered on the label. */
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    color: var(--fg-mid);
    font-size: 12px;
  }

  /* A tool that destroys: set apart from those before it by a line, and red
     when pointed at. */
  .tool.danger {
    position: relative;
    margin-left: 9px;
  }

  .tool.danger::before {
    content: "";
    position: absolute;
    left: -6px;
    top: 5px;
    bottom: 5px;
    width: 1px;
    background: var(--bg-3);
  }

  .tool.danger:hover {
    color: var(--danger);
  }

  .tool:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .tool.new {
    width: 100%;
  }

  /* Claude's usage at the bottom of the sidebar: dim, its percentages colored by how near the limit (F51-3). */
  /* Claude's usage at the sidebar's bottom (F51-3): a row each limit, with
     a meter, its use and the time left; the bottom row's text level with the
     key bar's. No line of its own. */
  /* One grid for both rows, so meters, uses and times line up in columns. */
  /* The sidebar's foot: Settings on its own row, then the usage rows; the
     bottom row's text level with the key bar's, 9 pixels above the edge. */
  .sidebar-foot {
    display: flex;
    flex-direction: column;
    row-gap: 8px;
    margin: auto -8px -14px;
    padding: 6px 16px 9px;
  }

  /* Its text starts where the usage rows' does; only its hover reaches out. */
  .tool.settings {
    align-self: flex-start;
    margin: -4px -8px;
    /* As the key bar's line, so alone at the bottom it sits level with it. */
    line-height: 16px;
    white-space: nowrap;
  }

  .usage {
    display: grid;
    grid-template-columns: 16px minmax(24px, 1fr) auto auto;
    align-items: center;
    column-gap: 8px;
    row-gap: 4px;
    font-size: 11px;
    line-height: 16px;
    font-variant-numeric: tabular-nums;
    color: var(--fg-dim);
    white-space: nowrap;
    cursor: default;
  }

  /* A row's parts sit in the usage grid's columns; it only carries its level. */
  .limit {
    display: contents;
    --fill: var(--fg-mid);
  }

  .meter {
    position: relative;
    height: 4px;
    border-radius: 2px;
    background: var(--bg-3) linear-gradient(var(--fill), var(--fill)) no-repeat;
    background-size: var(--used) 100%;
  }

  /* How much of the window has passed: past it, the limit is reached before
     it resets at this pace. */
  .meter.paced::after {
    content: "";
    position: absolute;
    left: var(--pace);
    top: -2px;
    width: 1px;
    height: 8px;
    background: var(--fg-dim);
  }

  .limit-left {
    text-align: right;
  }

  .limit b {
    text-align: right;
    font-weight: 500;
    color: var(--fg);
  }

  .limit.warm {
    --fill: var(--amber);
  }

  .limit.warm b {
    color: var(--amber);
  }

  .limit.hot {
    --fill: var(--danger);
  }

  .limit.hot b {
    color: var(--danger);
    font-weight: 700;
  }

  /* No agent told it for a while: dim, with when it was told. */
  .limit.stale {
    --fill: var(--line-strong);
  }

  .limit.stale b {
    color: var(--fg-dim);
  }

  /* Narrow, the time left goes; the tooltip keeps it. */
  @container sidebar (max-width: 189px) {
    .usage {
      grid-template-columns: 16px minmax(24px, 1fr) auto;
    }

    .limit-left {
      display: none;
    }
  }

  .usage-alert {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }

  .usage-alert.warm {
    color: var(--amber);
  }

  .usage-alert.hot {
    color: var(--danger);
    font-weight: 600;
  }

  .groups {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .groups[hidden],
  .group[hidden] {
    display: none;
  }

  .group {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  /* The line between the groups (F27): their border, with room to grab it. */
  .split {
    flex: 0 0 6px;
    margin: 0 -3px;
    position: relative;
    z-index: 1;
    cursor: col-resize;
  }

  .split + .group {
    border-left: 1px solid var(--line);
  }

  .tabrow {
    flex-shrink: 0;
    display: flex;
    align-items: stretch;
    border-bottom: 1px solid var(--line);
  }

  .tabbar {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: stretch;
    gap: 4px;
    padding: 0 12px;
    /* Scrolling a tab into view keeps it clear of the padding. */
    scroll-padding-inline: 12px;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }

  .tab {
    position: relative;
    display: flex;
    align-items: center;
    /* Tabs keep their width; a narrow bar scrolls instead of squeezing them
       until their names overlap. */
    flex-shrink: 0;
  }

  /* The whole tab answers the pointer, so tabs read as tabs, not as one
     line of names (design review). */
  .tab:hover {
    background: var(--bg-2);
  }

  /* An inset line, which the scrolling tab bar cannot clip: bright in the
     focused group, dim in the other (F17). */
  .tab.shown {
    box-shadow: inset 0 -2px 0 var(--fg-dim);
  }

  /* The tab with the keyboard: a blue line and a lighter ground. */
  .group.focused .tab.shown {
    background: var(--accent-bg);
    box-shadow: inset 0 -2px 0 var(--accent);
  }

  .tab button {
    width: auto;
    gap: 5px;
    padding: 6px 4px 6px 10px;
    border-radius: 0;
    color: var(--fg-mid);
    white-space: nowrap;
  }

  .new-tabs {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: 8px;
    padding-left: 12px;
    border-left: 1px solid var(--line);
    align-self: center;
  }

  /* Without tabs before them, nothing needs setting apart. */
  .new-tabs:first-child {
    margin-left: 0;
    padding-left: 0;
    border-left: 0;
  }

  .new-tab {
    width: auto;
    gap: 6px;
    padding: 2px 8px;
    border-radius: 5px;
    color: var(--fg-mid);
    font-size: 12px;
    white-space: nowrap;
  }

  .tab-menu,
  .context-menu {
    position: fixed;
    z-index: 5;
    min-width: 200px;
    padding: 4px;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--bg-1);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
  }

  .tab-menu button,
  .context-menu button {
    gap: 10px;
    padding: 6px 8px;
    border-radius: 5px;
    color: var(--fg-strong);
  }

  /* The key follows what it does, at the right edge (F33-1). */
  .tab-menu button kbd {
    margin-left: auto;
  }

  .tab-menu-label {
    flex: 1;
    text-align: left;
  }

  .tab-menu-kind {
    font-size: 11px;
    color: var(--fg-dim);
  }

  .tab-menu-divider {
    margin: 4px 8px;
    border: 0;
    border-top: 1px solid var(--line);
  }

  .tab-menu button.highlighted,
  .context-menu button.highlighted {
    background: var(--bg-3);
  }

  .context-menu {
    z-index: 6;
  }

  .tab-menu-keys {
    margin: 4px 0 0;
    padding: 6px 8px 2px;
    border-top: 1px solid var(--line);
    font-size: 11px;
    color: var(--fg-dim);
  }

  .new-tab .plus {
    font-size: 15px;
    line-height: 1;
  }

  .new-tab:hover {
    background: var(--bg-2);
    color: var(--fg-strong);
  }

  .tab.shown button {
    color: var(--fg-strong);
  }

  /* The other group's shown tab: its name a step dimmer than the focused
     one's, so the line is not the only sign of where the keyboard is (F17-1). */
  .group:not(.focused) .tab.shown button {
    color: var(--fg);
  }

  /* Both kinds in one 12-pixel box, so ✱ and >_ weigh the same. */
  .tab-kind {
    display: inline-block;
    width: 12px;
    text-align: center;
    line-height: 1;
    font-family: Menlo, monospace;
    font-size: 10px;
    color: var(--fg-dim);
  }

  .tab-kind.agent {
    font-size: 12px;
    color: #a8664d;
  }

  .tab.shown .tab-kind.agent {
    color: #d97757;
  }

  .tab.shown .tab-kind {
    color: var(--fg-mid);
  }

  .tab button:hover {
    background: transparent;
    color: var(--fg-strong);
  }

  .rename.invalid {
    border-color: var(--danger);
  }

  .rename-problem {
    position: fixed;
    z-index: 5;
    margin: 0;
    padding: 4px 8px;
    border: 1px solid #5a2f2f;
    border-radius: 5px;
    background: var(--danger-bg);
    color: var(--danger);
    font-size: 11px;
    pointer-events: none;
  }

  .rename {
    margin: 4px 6px;
    padding: 2px 6px;
    border: 1px solid #3b4a63;
    border-radius: 4px;
    background: var(--bg-1);
    color: var(--fg-strong);
    font: inherit;
    outline: none;
  }

  .rename:focus {
    border-color: var(--accent);
  }

  /* × dim and small, shown on the shown tab and the one pointed at, as
     Safari and Xcode do; hidden it keeps its place so tabs keep their width.
     ⌘W closes too. Under .tab, so .tab button's padding and color do not win. */
  .tab .close-tab {
    width: 16px;
    height: 16px;
    margin: 0 6px 0 0;
    padding: 0 !important;
    justify-content: center;
    border-radius: 4px;
    font-size: 12px;
    line-height: 1;
    color: var(--fg-dim);
    opacity: 0;
  }

  .tab.shown .close-tab,
  .tab:hover .close-tab {
    opacity: 1;
  }

  .tab .close-tab:hover {
    background: var(--bg-3);
    color: var(--fg-strong);
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    text-align: center;
    color: var(--fg-mid);
    line-height: 1.6;
  }

  .empty p {
    margin: 0;
  }

  .error {
    margin: 0;
    padding: 0 8px;
    color: var(--danger);
    font-size: 12px;
  }

  main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  /* Aide at the top of the sidebar, experimental. */
  .aide-entry {
    margin-bottom: 8px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--line);
  }

  /* Neutral: amber means something needs the user (F47), not a label. */
  .experimental {
    padding: 0 5px;
    border: 1px solid var(--line-strong);
    border-radius: 4px;
    color: var(--fg-mid);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0.02em;
    line-height: 15px;
  }

  /* A title with a badge: side by side, the badge centered on the title. */
  .titled {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  /* Aide's marks as one unit: the blue count of what needs the user, then
     the grey count of done work to review, which waits on no one. */
  .aide-marks {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .aide-review {
    min-width: 16px;
    box-sizing: border-box;
    padding: 0 5px;
    border-radius: 8px;
    /* Grey, not blue: something to look at, not someone waiting; dark
       enough to stay a pill on every ground it sits on, hover included. */
    background: var(--line-strong);
    color: var(--fg);
    font-size: 11px;
    font-weight: 600;
    line-height: 16px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  /* After Show sidebar's key, 10 pixels on, centered on the button's line. */
  .tool.show .aide-marks {
    margin-left: 4px;
    align-self: center;
  }

  .aide-count {
    min-width: 16px;
    padding: 0 5px;
    border-radius: 8px;
    /* White on it reads at 5:1; on #3b82f6 it was 3.7:1. */
    background: var(--accent-strong);
    color: #ffffff;
    font-size: 11px;
    font-weight: 600;
    line-height: 16px;
    text-align: center;
  }

  .aide-backdrop {
    position: fixed;
    z-index: 6;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
  }

  .aide-popup {
    position: fixed;
    z-index: 6;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(calc(1040px * var(--ui-zoom, 1)), calc(100% - 32px));
    height: min(calc(600px * var(--ui-zoom, 1)), calc(100% - 64px));
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border: 1px solid var(--line-strong);
    border-radius: 9px;
    background: var(--bg-1);
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.7);
    /* Its ground is the sidebar's hover color: hover a step lighter. */
    --hover: var(--bg-3);
  }

  .aide-head {
    align-items: center;
  }

  /* A source's trouble at the header's end: dim while it mends itself,
     amber when the user must act. */
  .aide-trouble {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 0 0 0 auto;
    font-size: 12px;
    color: var(--fg-dim);
  }

  .aide-trouble.user {
    color: var(--amber);
  }

  /* The invitation to connect a source, at the key bar's end. */
  .aide-invite {
    margin-left: auto;
    flex: none;
    color: var(--fg-dim);
  }

  .aide-invite .tool,
  .aide-trouble .tool {
    display: inline-flex;
    width: auto;
    margin: -4px 0;
  }

  /* A source needs the user: beside Aide's count, not part of it. */
  .aide-alert {
    color: var(--amber);
    font-weight: 700;
  }




  /* The feed: one card a line or two, newest first. */
  /* The items on the left, the highlighted one whole on the right. */
  .aide-body {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .aide {
    flex: 1 1 0;
    min-width: 0;
    overflow-y: auto;
    /* No top padding, so a stuck label meets the top edge; the scroll
       padding keeps a row scrolled to from hiding under it. */
    padding: 0 16px 12px 20px;
    scroll-padding-top: 24px;
  }

  .aide-preview {
    flex: 1 1 0;
    min-width: 0;
    overflow-y: auto;
    padding: 12px 20px 12px 16px;
    border-left: 1px solid var(--line);
  }

  /* The user's comment under the item: set off as their own. */
  .aide-comment {
    margin-top: 12px;
    padding: 8px 10px;
    border-left: 2px solid var(--accent);
    border-radius: 0 6px 6px 0;
    background: var(--accent-bg);
  }

  /* Sending an item to an agent (F53): where it goes, the box, why not. */
  .aide-send {
    outline: none;
  }

  .aide-send-label {
    margin: 12px 0 4px;
    font-size: 12px;
    color: var(--fg-mid);
  }

  .aide-targets {
    list-style: none;
    margin: 0;
    padding: 2px;
    border: 1px solid var(--line);
    border-radius: 6px;
    max-height: 120px;
    overflow-y: auto;
  }

  .aide-targets.focused {
    border-color: var(--accent);
  }

  .aide-targets button {
    width: 100%;
    padding: 3px 8px;
    font-size: 12px;
    color: var(--fg);
  }

  .aide-targets button.chosen {
    background: var(--accent-bg);
    color: var(--fg-strong);
  }

  /* A tab that cannot take it now, as at work: dim, with why. */
  .aide-targets button.busy {
    color: var(--fg-dim);
  }

  .aide-target-state {
    color: var(--fg-dim);
  }

  .aide-send-none {
    padding: 3px 8px;
    font-size: 12px;
    color: var(--fg-dim);
  }

  .aide-send-error {
    margin: 6px 0 0;
    font-size: 12px;
    color: var(--amber);
  }

  /* A workspace proposed for a thread (F56). */
  .aide-workspace {
    outline: none;
  }

  .aide-workspace-why {
    margin: 0 0 8px;
    font-size: 12px;
    color: var(--fg-mid);
  }

  .aide-workspace-field {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 6px 0;
    font-size: 12px;
  }

  .aide-workspace-field > span:first-child {
    flex: none;
    width: 72px;
    color: var(--fg-mid);
  }

  .aide-workspace-field input:not([type="checkbox"]) {
    flex: 1;
    min-width: 0;
    padding: 4px 8px;
    border: 1px solid var(--line-strong);
    border-radius: 4px;
    background: var(--bg-1);
    color: var(--fg-strong);
    font: inherit;
  }

  .aide-workspace-field input.mono {
    font-family: Menlo, monospace;
  }

  .aide-workspace-repos {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
  }

  .aide-workspace-repos label {
    color: var(--fg);
    white-space: nowrap;
  }

  .aide-workspace-steps {
    margin: 4px 0 10px;
  }

  .aide-workspace-steps p {
    margin: 3px 0;
    font-size: 12px;
  }

  .aide-workspace-steps .done {
    color: var(--success);
  }

  .aide-workspace-steps .now {
    color: var(--fg-strong);
  }

  .aide-workspace-steps .failed {
    color: var(--amber);
  }

  .aide-workspace-steps .later {
    color: var(--fg-dim);
  }

  /* What was approved, as text: it no longer changes. */
  .aide-workspace-values {
    display: grid;
    grid-template-columns: 72px 1fr;
    gap: 4px 8px;
    margin: 0 0 8px;
    font-size: 12px;
  }

  .aide-workspace-values dt {
    color: var(--fg-dim);
  }

  .aide-workspace-values dd {
    margin: 0;
    min-width: 0;
    color: var(--fg);
    overflow-wrap: anywhere;
  }

  .aide-workspace-values .strong {
    color: var(--fg-strong);
  }

  .aide-workspace-values .mono,
  .aide-workspace-made .mono {
    font-family: Menlo, monospace;
  }

  .aide-workspace-instruction {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    white-space: pre-wrap;
  }

  .aide-workspace-instruction.open {
    display: block;
  }

  .aide-workspace-made {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--fg-mid);
  }

  .aide-sent {
    margin: 12px 0 0;
    font-size: 12px;
    color: var(--fg-mid);
  }

  .aide-sent-text {
    margin-top: 4px;
    font-size: 12px;
    color: var(--fg-dim);
  }

  .aide-sent-text pre {
    margin: 4px 0 0;
    white-space: pre-wrap;
    font: 12px Menlo, monospace;
    color: var(--fg-mid);
  }

  .link-button {
    display: inline;
    width: auto;
    padding: 0;
    color: var(--accent-soft);
    font-size: 12px;
  }

  .link-button:hover {
    background: none;
    text-decoration: underline;
  }

  .aide-item-actions {
    display: flex;
    gap: 4px;
  }

  .aide-comment-input {
    width: 100%;
    box-sizing: border-box;
    margin-top: 12px;
    padding: 8px 10px;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    background: var(--bg-0);
    color: var(--fg-strong);
    font: inherit;
    font-size: 13px;
    line-height: 1.4;
    resize: vertical;
  }

  /* Gray at rest, blue while typing in it. */
  .aide-comment-input:focus {
    outline: none;
    border-color: var(--accent);
  }

  .aide-comment-keys {
    margin: 4px 0 0;
    font-size: 11px;
    color: var(--fg-dim);
  }


  .aide-comment-button {
    margin: 8px 0 0 -8px;
  }

  .aide-commented {
    color: var(--accent-soft);
  }













  /* The list (F50-10): sections in a fixed order, a row an item. */
  /* A section's label sticks at the list's top while the section scrolls
     under it, and the next section's pushes it up (design review). */
  .aide-section {
    position: sticky;
    top: 0;
    z-index: 1;
    margin: 0;
    height: 24px;
    line-height: 24px;
    background: var(--bg-1);
    font-size: 11px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-dim);
  }

  .aide-group + .aide-group {
    margin-top: 8px;
  }

  .aide-section b {
    margin-left: 4px;
    color: var(--fg);
    font-weight: 600;
  }

  .aide-nothing {
    margin: 0 0 4px;
    padding: 4px 0;
    font-size: 12px;
    color: var(--fg-dim);
  }


  /* A row: where it came from as one glyph, its place, its time; under them
     its summary. State shows in weight and brightness, not color. */
  .aide-row {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    grid-template-areas: "glyph where time" ". summary summary";
    align-items: baseline;
    column-gap: 8px;
    row-gap: 1px;
    padding: 5px 8px;
    color: var(--fg);
  }

  /* Pointing only tints a row; a click selects it (F50-3). */
  .aide-row:hover {
    background: var(--bg-2);
  }

  .aide-row.highlighted:hover {
    background: var(--accent-bg);
  }

  .aide-open {
    order: 9;
    margin: -4px -8px -4px auto;
  }

  .aide-glyph {
    grid-area: glyph;
    text-align: center;
    font-family: Menlo, monospace;
    font-size: 11px;
  }

  .aide-glyph.agent {
    color: #d97757;
  }

  .aide-glyph.slack {
    color: #d29be8;
  }

  /* A message's text as written, its line breaks kept. */
  .aide-slack-text {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  /* A summary Claude wrote, a step dimmer than people's words and labeled (F54-3). */
  .aide-digest {
    margin: 12px 0 0;
    padding: 8px 0 8px 12px;
    border-left: 2px solid var(--line-strong);
  }

  .aide-digest p {
    margin: 0;
  }

  .aide-digest-label {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--fg-dim);
  }

  /* A point a paragraph, a little apart. */
  .aide-digest-text {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 4px;
    font-size: 13px;
    color: var(--fg);
    overflow-wrap: anywhere;
  }

  .aide-digest-failed {
    margin-top: 4px !important;
    font-size: 12px;
    color: var(--fg-mid);
  }

  /* The thread around a message, a line each, the message whole (F54-2). */
  .aide-context {
    margin: 12px 0;
  }

  .aide-context-head {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 12px 0 4px;
    font-size: 11px;
    color: var(--fg-dim);
  }

  .aide-context .aide-context-head {
    margin-top: 0;
  }

  .aide-summarize {
    width: auto;
    margin: -4px 0 -4px auto;
    color: var(--fg-dim);
  }

  .aide-summarize.lit {
    color: var(--fg);
  }

  .aide-context-line {
    display: grid;
    grid-template-columns: 96px auto 1fr;
    gap: 0 8px;
    align-items: baseline;
    line-height: 18px;
    font-size: 12px;
  }

  .aide-context-line .who {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--fg);
  }

  .aide-context-line .when {
    font-size: 11px;
    color: var(--fg-dim);
  }

  .aide-context-line .what {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--fg-mid);
  }

  .aide-context-line.open .what,
  .aide-context-line.item .what {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .aide-context-line.item {
    margin: 4px 0;
  }

  .aide-context-line.item .what {
    font-size: 13px;
    color: var(--fg-strong);
  }

  .aide-context-line.you .what {
    color: var(--fg);
  }

  .aide-context-more {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    padding-left: 104px;
    line-height: 18px;
    font-size: 11px;
    color: var(--fg-dim);
  }

  /* Thread T, a tool button as the others, kept to the line's height. */
  .aide-context-more .tool {
    margin: -2px 0 -2px -8px;
    padding: 2px 8px;
  }

  /* A message's two buttons sit where an agent's Open does, at the end. */
  /* Aide's head in two lines (F50-11): where and the buttons, then the
     kind. Where gives way first; the buttons never shrink or break, and go
     whole to the next line, at its right, when where would be under 96px. */
  .aide-preview .notice-popup-head {
    flex-wrap: wrap;
    align-items: center;
    column-gap: 12px;
    row-gap: 2px;
  }

  .aide-preview .notice-popup-where {
    order: 1;
    flex: 1 1 96px;
    min-width: 96px;
    font-size: 13px;
    font-weight: 600;
  }

  .aide-open-buttons {
    order: 2;
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin: -4px -8px -4px auto;
  }

  .aide-open-buttons .tool {
    flex: none;
    white-space: nowrap;
  }

  .aide-preview .notice-popup-kind {
    order: 3;
    flex: 1 0 100%;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
  }

  .aide-open-buttons .aide-open {
    margin: 0;
  }

  .aide-where {
    grid-area: where;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
  }

  .aide-more {
    margin-left: 6px;
    font-size: 11px;
    color: var(--fg-dim);
  }

  .aide-time {
    grid-area: time;
    display: flex;
    gap: 6px;
    font-size: 11px;
    color: var(--fg-dim);
    font-variant-numeric: tabular-nums;
  }

  /* How long it has waited on the user: the one amber on the list. */
  .aide-waited {
    color: var(--amber);
  }

  .aide-summary {
    grid-area: summary;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--fg-mid);
  }

  /* What needs the user shows up to two lines: the question is the task. */
  .aide-row.waiting .aide-summary {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    white-space: normal;
  }

  .aide-row.open .aide-where {
    color: var(--fg-strong);
    font-weight: 600;
  }

  .aide-row.resolved,
  .aide-row.resolved .aide-summary,
  .aide-row.resolved .aide-glyph {
    color: var(--fg-dim);
  }

  .aide-older {
    margin-top: 12px;
    font-size: 12px;
    color: var(--fg-mid);
  }

  .aide-older summary {
    cursor: default;
    color: var(--fg-dim);
  }

  .aide-older p {
    margin: 4px 0 0;
  }

  .aide-older-time {
    color: var(--fg-dim);
    font-variant-numeric: tabular-nums;
  }

  .aide-end {
    margin: 12px 0 4px;
    font-size: 11px;
    color: var(--fg-dim);
    text-align: center;
  }

  .aide-empty {
    color: var(--fg-dim);
  }

  /* The recent tabs list (F21), in the middle of the window. */
  .switcher {
    position: fixed;
    z-index: 5;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    /* Only the rows are zoomed (F32), so the box scales its own sizes. */
    max-width: calc(100% - 32px);
    padding: calc(8px * var(--ui-zoom, 1));
    border: 1px solid var(--line-strong);
    border-radius: calc(7px * var(--ui-zoom, 1));
    background: var(--bg-2);
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.7);
  }

  /* Dims the window behind the list, so the list stands out (F21-2). */
  .switcher-backdrop {
    position: fixed;
    z-index: 5;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    pointer-events: none;
  }

  /* Tabs side by side, as ⌘Tab shows apps, wrapping when many. */
  .switch-tiles {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
  }

  .switch-tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    width: 116px;
    padding: 12px 8px 8px;
    border: 1px solid transparent;
    border-radius: 6px;
    color: var(--fg);
  }

  .switch-tile.highlighted {
    border-color: var(--accent);
    background: #2a3242;
    color: #ffffff;
  }

  .switch-kind {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    border-radius: 8px;
    background: var(--bg-3);
    font-family: Menlo, monospace;
    font-size: 16px;
    color: var(--fg-mid);
  }

  .switch-kind.agent {
    font-size: 22px;
    color: #d97757;
  }

  .switch-tile.highlighted .switch-kind {
    background: #3a4558;
  }

  .switch-label {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    max-width: 100%;
    overflow: hidden;
    overflow-wrap: anywhere;
    text-align: center;
    font-size: 12px;
    line-height: 1.3;
    min-height: 2.6em;
  }

  .switch-meta {
    display: flex;
    align-items: center;
    gap: 5px;
    min-height: 14px;
  }

  .switch-group {
    width: 16px;
    height: 11px;
    color: var(--fg-dim);
  }

  .switch-tile.highlighted .switch-group {
    color: var(--accent-soft);
  }

  .switcher-keys {
    margin: 4px 0 0;
    padding: 6px 8px 2px;
    border-top: 1px solid var(--line-strong);
    text-align: center;
    font-size: 11px;
    color: var(--fg-dim);
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 0 12px;
    padding: 14px 12px 12px 20px;
    border-bottom: 1px solid var(--line);
  }

  .summary {
    flex: 1 1 0;
    min-width: 0;
  }

  .tools {
    display: flex;
    gap: 4px;
    margin-top: -4px;
  }


  h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
  }

  .repos {
    flex-basis: 100%;
    margin: 6px 0 0;
    display: flex;
    flex-wrap: wrap;
    gap: 4px 28px;
    font-family: Menlo, monospace;
    font-size: 12px;
  }

  .branch {
    color: var(--fg-mid);
  }

  /* A repository, its branch and its changes (F38), spaced as words. */
  .repo {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
  }

  .git {
    display: inline-flex;
    gap: 6px;
    margin-left: 4px;
    font-size: 11px;
  }

  .git .staged {
    color: var(--success);
  }

  .git .modified {
    color: var(--amber);
  }

  .git .deleted {
    color: var(--danger);
  }

  .git .untracked {
    color: var(--fg);
  }

  .git .unpushed,
  .git .ahead,
  .git .behind {
    color: var(--accent-soft);
  }

  .terminals {
    flex: 1;
    min-height: 0;
    position: relative;
    overflow: hidden;
  }

  .terminals :global(.pane) {
    position: absolute;
    inset: 0;
    padding: 8px 0 0 12px;
  }

  /* A terminal's columns and rows while its size changes (F37). */
  .terminals :global(.terminal-size) {
    position: absolute;
    top: 50%;
    left: 50%;
    z-index: 4;
    transform: translate(-50%, -50%);
    padding: 10px 20px;
    border: 1px solid var(--accent-soft);
    border-radius: 10px;
    background: var(--accent-bg);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.6);
    color: #ffffff;
    font: 600 22px Menlo, monospace;
    pointer-events: none;
    opacity: 0;
    transition: opacity 0.2s;
  }

  .terminals :global(.terminal-size.shown) {
    opacity: 1;
    transition: none;
  }

  /* The terminal dropped files go to (F30-2). */
  .terminals :global(.pane.drop-target) {
    outline: 1px solid var(--accent-soft);
    outline-offset: -1px;
  }

  .terminals :global(.pane[hidden]) {
    display: none;
  }

  /* What the item has besides its text, while labeled (F55). */
  .aide-copy-extras {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin: 0 0 8px;
    padding-left: 16px;
    font-size: 11px;
    color: var(--fg-mid);
  }

  .aide-copy-extras > span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .aide-copy-extras .copyable,
  .aide-copy-extras a {
    color: var(--fg);
  }

  /* What was copied, for a moment: a toast above the key bar. */
  .aide-copy-note {
    position: fixed;
    bottom: 48px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 20;
    max-width: 60vw;
    padding: 6px 12px;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    background: var(--bg-3);
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.35);
    color: var(--success);
    font-size: 12px;
    line-height: 16px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    pointer-events: none;
    zoom: var(--ui-zoom, 1);
  }

  .aide-copy-note.dim {
    color: var(--fg-mid);
  }

  .aide-copy-value {
    font-family: Menlo, monospace;
    font-size: 11px;
    color: var(--fg-strong);
  }
</style>
