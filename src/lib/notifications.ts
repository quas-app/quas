/**
 * Agent notifications (F47): what an agent tab's hooks report that the user
 * should come back for, one per tab, read once the tab is looked at. Plain
 * data and functions returning new lists, so the page can keep them in
 * reactive state and these rules can be tested without a page.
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
};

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
 * Of each tab's notifications, every unread one and the latest read one
 * (F47-2); the list is newest first.
 */
function pruned(list: Notice[]): Notice[] {
  const read = new Set<string>();
  return list.filter((notice) => {
    if (!notice.read) return true;
    if (read.has(notice.terminal)) return false;
    read.add(notice.terminal);
    return true;
  });
}

/** Adds `notice` first, keeping its tab's unread ones and latest read one (F47-2). */
export function notify(list: Notice[], notice: Notice): Notice[] {
  return pruned([notice, ...list]);
}

/**
 * The list with tab `terminal`'s notifications read, of which only the
 * latest stays (F47-2); the same list when there is nothing to read.
 */
export function markRead(list: Notice[], terminal: string): Notice[] {
  if (!list.some((notice) => notice.terminal === terminal && !notice.read)) return list;
  return pruned(list.map((notice) => (notice.terminal === terminal ? { ...notice, read: true } : notice)));
}

/** The list without `notice` (F47-5). */
export function removeNotice(list: Notice[], notice: Notice): Notice[] {
  return list.filter((each) => each.terminal !== notice.terminal || each.at !== notice.at);
}

export function removeTab(list: Notice[], terminal: string): Notice[] {
  return list.filter((notice) => notice.terminal !== terminal);
}

export function removeWorkspace(list: Notice[], workspace: string): Notice[] {
  return list.filter((notice) => notice.workspace !== workspace);
}

export function unread(list: Notice[]): number {
  return list.filter((notice) => !notice.read).length;
}

/** A workspace's notifications, newest first (F47-3). */
export function inWorkspace(list: Notice[], workspace: string): Notice[] {
  return list.filter((notice) => notice.workspace === workspace).sort((a, b) => b.at - a.at);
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
      typeof notice.read === "boolean",
  );
}
