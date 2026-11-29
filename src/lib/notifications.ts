/**
 * Agent notifications (F47): what agent tabs' hooks report, kept as one
 * history that the sidebar, the tab bar and Aide (F50) all show from: the
 * sidebar a tab's unread ones and latest read one, Aide all of it. Plain data
 * and functions returning new lists, so the page can keep them in reactive
 * state and these rules can be tested without a page.
 */

/** What a notification says: the agent needs input, or ended its turn. */
export type NoticeKind = "input" | "done";

export type Notice = {
  /** Directory of the workspace the tab belongs to. */
  workspace: string;
  /** The tab's own id, which it keeps across restarts (F20-9). */
  terminal: string;
  /** The tab's name when it notified, shown while the tab is not open. */
  tab: string;
  kind: NoticeKind;
  /** What it is about, in one line, if the hook told (F47-9). */
  detail?: string;
  /** The same, whole, for its popup (F47-12). */
  text?: string;
  /** When it notified, in milliseconds since the epoch. */
  at: number;
  read: boolean;
  /**
   * Put away: removed by the user or its tab closed. Out of the sidebar and
   * the tab bar, still in the history Aide shows (F50-4).
   */
  dismissed?: boolean;
  /**
   * Dealt with (F50-10): its agent worked again, or the user marked it so.
   * A done notification read is dealt with too; one needing input is only
   * once answered.
   */
  resolved?: boolean;
};

/** How many notifications the history keeps, besides any still unread. */
export const HISTORY_KEEP = 300;

/**
 * What a hook event means here (F47-1): a notification, the agent working
 * again, which reads its tab's notification (F47-4), or nothing, as for a
 * session starting or ending.
 */
export function hookActivity(event: string): NoticeKind | "working" | null {
  switch (event) {
    case "PermissionRequest":
    case "Notification":
      return "input";
    case "Stop":
    case "StopFailure":
      return "done";
    case "UserPromptSubmit":
    case "PostToolUse":
      return "working";
    default:
      return null;
  }
}

/**
 * Whether it is dealt with (F50-10), the one state every view follows: its
 * agent worked again or the user marked it, its tab closed, or it says done
 * and was seen. Seeing alone leaves one needing input to deal with.
 */
export const dealtWith = (notice: Notice) => !!notice.resolved || !!notice.dismissed || (notice.kind === "done" && notice.read);

/**
 * The history newest first, split into what the page keeps, every unread
 * one and the newest of the rest, and what leaves it for the kept history
 * on disk (F50-4).
 */
function split(list: Notice[]): [Notice[], Notice[]] {
  let kept = 0;
  const stays: Notice[] = [];
  const leaves: Notice[] = [];
  for (const notice of list) (!dealtWith(notice) || ++kept <= HISTORY_KEEP ? stays : leaves).push(notice);
  return [stays, leaves];
}

const pruned = (list: Notice[]) => split(list)[0];

/** Adds `notice` first (F47-2). */
export function notify(list: Notice[], notice: Notice): Notice[] {
  return pruned([notice, ...list]);
}

/** Adds `notice` first, and gives what leaves the page's store for the kept history. */
export function notifyLeaving(list: Notice[], notice: Notice): [Notice[], Notice[]] {
  return split([notice, ...list]);
}

/** The list with tab `terminal`'s notifications read; the same list when there is nothing to read. */
export function markRead(list: Notice[], terminal: string): Notice[] {
  if (!list.some((notice) => notice.terminal === terminal && !notice.read)) return list;
  return list.map((notice) => (notice.terminal === terminal ? { ...notice, read: true } : notice));
}

const same = (a: Notice, b: Notice) => a.terminal === b.terminal && a.at === b.at;
const dismiss = (notice: Notice): Notice => ({ ...notice, read: true, dismissed: true });

/** The list with tab `terminal`'s notifications dealt with, as when its agent works again (F50-10). */
export function resolveTab(list: Notice[], terminal: string): Notice[] {
  if (!list.some((notice) => notice.terminal === terminal && !notice.resolved)) return list;
  return list.map((notice) => (notice.terminal === terminal ? { ...notice, resolved: true } : notice));
}

/** The list with `notice` marked dealt with, or with `resolved` false not (F50-10). */
export function resolveNotice(list: Notice[], notice: Notice, resolved = true): Notice[] {
  return list.map((each) => (same(each, notice) ? { ...each, resolved, read: each.read || resolved } : each));
}

/** The list with `notice` dealt with, as the sidebar's Done ⌫ and Aide's E do (F47-5). */
export function removeNotice(list: Notice[], notice: Notice): Notice[] {
  return resolveNotice(list, notice);
}

/** The list with a closed tab's notifications put away (F47-6). */
export function removeTab(list: Notice[], terminal: string): Notice[] {
  return list.map((notice) => (notice.terminal === terminal ? dismiss(notice) : notice));
}

/** The list with a workspace's open notifications dealt with, as Clear Notifications does (F47-5). */
export function clearWorkspace(list: Notice[], workspace: string): Notice[] {
  return list.map((notice) => (notice.workspace === workspace && !dealtWith(notice) ? { ...notice, resolved: true, read: true } : notice));
}

/** The list without a removed workspace's notifications, history and all. */
export function removeWorkspace(list: Notice[], workspace: string): Notice[] {
  return list.filter((notice) => notice.workspace !== workspace);
}

/** How many agents wait on the user: their needing input not dealt with. */
export function waiting(list: Notice[]): number {
  return list.filter((notice) => notice.kind === "input" && !dealtWith(notice)).length;
}

/**
 * A tab's mark in the tab bar (F47-4): its needing input until dealt with,
 * else its done until seen.
 */
export function unreadOf(list: Notice[], terminal: string): Notice | undefined {
  const open = list.filter((notice) => notice.terminal === terminal && !dealtWith(notice));
  return open.find((notice) => notice.kind === "input") ?? open[0];
}

/**
 * What the sidebar shows of a workspace, newest first: the agents blocked on
 * the user, one card a tab, its latest needing input not dealt with (F47-3).
 */
export function inWorkspace(list: Notice[], workspace: string): Notice[] {
  const tabs = new Set<string>();
  return list
    .filter((notice) => notice.workspace === workspace && notice.kind === "input" && !dealtWith(notice))
    .sort((a, b) => b.at - a.at)
    .filter((notice) => !tabs.has(notice.terminal) && !!tabs.add(notice.terminal));
}

/** Whether a workspace has done work not yet seen, for its dot in the sidebar. */
export function toReviewIn(list: Notice[], workspace: string): boolean {
  return list.some((notice) => notice.workspace === workspace && notice.kind === "done" && !dealtWith(notice));
}

/** How long ago `at` was at `now`: `now`, `3m`, `2h` or `4d` (F47-3). */
export function ago(at: number, now: number): string {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h`;
  return `${Math.floor(hours / 24)}d`;
}

/** Notifications as kept (F47-6), leaving out any that are malformed. */
export function readNotices(value: unknown): Notice[] {
  if (!Array.isArray(value)) return [];
  return value.filter(
    (notice): notice is Notice =>
      typeof notice === "object" &&
      notice !== null &&
      typeof notice.workspace === "string" &&
      typeof notice.terminal === "string" &&
      typeof notice.tab === "string" &&
      (notice.kind === "input" || notice.kind === "done") &&
      (notice.detail === undefined || typeof notice.detail === "string") &&
      (notice.text === undefined || typeof notice.text === "string") &&
      typeof notice.at === "number" &&
      typeof notice.read === "boolean" &&
      (notice.dismissed === undefined || typeof notice.dismissed === "boolean") &&
      (notice.resolved === undefined || typeof notice.resolved === "boolean"),
  );
}

/**
 * The history with reports Aide kept apart before it shared this one (F50)
 * added, read and put away, each once; `old` as Aide kept them.
 */
export function withOldReports(list: Notice[], old: unknown): Notice[] {
  if (!Array.isArray(old)) return list;
  const added: Notice[] = [];
  for (const item of old) {
    if (typeof item !== "object" || item === null) continue;
    const { source: _source, ...rest } = item as Record<string, unknown>;
    const [notice] = readNotices([{ ...rest, read: true, dismissed: true }]);
    if (notice && ![...list, ...added].some((each) => same(each, notice))) added.push(notice);
  }
  return pruned([...list, ...added].sort((a, b) => b.at - a.at));
}
