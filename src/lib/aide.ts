/**
 * Aide (experimental): what may need the user, from the agents' reports,
 * which it shares with the notifications (F47), as one feed. Plain data
 * and functions, tested without a page.
 */

import type { Notice } from "$lib/notifications";

/** An agent's report, from the notifications' history (F47). */
export type AgentItem = Notice & { source: "agent" };

/** An item of the feed; each source adds its own kind. */
export type FeedItem = AgentItem;

/** Where an item came from. */
export type Source = FeedItem["source"];

/** How each source shows, as one glyph and a name; every source has its own, so none shows as another. */
export const SOURCES: Record<Source, { glyph: string; name: string }> = {
  agent: { glyph: "✱", name: "Agent" },
};


/** One feed, newest first, each report once. */
export function feed(notices: Notice[]): FeedItem[] {
  // A report is in the page and the kept history at once while a page of history loads.
  const reports = new Set<string>();
  const agent: AgentItem[] = [];
  for (const notice of notices) {
    const key = `${notice.terminal}:${notice.at}`;
    if (reports.has(key)) continue;
    reports.add(key);
    agent.push({ ...notice, source: "agent" });
  }
  return agent.sort((a, b) => b.at - a.at);
}

/** The key an item's comment is kept under: an agent's report by its tab and time. */
export function itemKey(item: FeedItem): string {
  return `agent:${item.terminal}:${item.at}`;
}

/** The comments with `text` for `key`, or without it when `text` is blank. */
export function withComment(comments: Record<string, string>, key: string, text: string): Record<string, string> {
  const { [key]: _old, ...rest } = comments;
  return text.trim() ? { ...rest, [key]: text } : rest;
}

/** Comments as kept, leaving out any that are not text. */
export function readComments(value: unknown): Record<string, string> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return {};
  return Object.fromEntries(Object.entries(value).filter((entry): entry is [string, string] => typeof entry[1] === "string"));
}

/** Where an item is in being dealt with (F50-10). */
export type ItemState = "open" | "seen" | "resolved";

/** A row of the list: an item, or for a tab's done reports the latest with the rest under it. */
export type Row = { key: string; item: FeedItem; state: ItemState; older: FeedItem[] };

export type Sections = { needsYou: Row[]; toReview: Row[]; earlier: Row[] };

/**
 * An item's state: an agent's report is dealt with once resolved, put away,
 * or, when it says done, read; needing input it is seen once read.
 */
export function itemState(item: FeedItem): ItemState {
  if (item.resolved || item.dismissed || (item.kind === "done" && item.read)) return "resolved";
  return item.read ? "seen" : "open";
}

/**
 * The list's three sections (F50-10): what needs the user, waiting longest
 * first; done reports not yet looked at, one row a tab, latest tab first;
 * and everything dealt with, newest first.
 */
export function sections(items: FeedItem[]): Sections {
  const needsYou: Row[] = [];
  const earlier: Row[] = [];
  const review = new Map<string, FeedItem[]>();
  for (const item of items) {
    const state = itemState(item);
    const row = { key: itemKey(item), item, state, older: [] };
    if (state === "resolved") earlier.push(row);
    else if (item.source === "agent" && item.kind === "done") review.set(item.terminal, [...(review.get(item.terminal) ?? []), item]);
    else needsYou.push(row);
  }
  const toReview = [...review.values()].map((reports) => {
    const [latest, ...older] = reports.sort((a, b) => b.at - a.at);
    return { key: itemKey(latest), item: latest, state: itemState(latest), older };
  });
  return {
    needsYou: needsYou.sort((a, b) => a.item.at - b.item.at),
    toReview: toReview.sort((a, b) => b.item.at - a.item.at),
    earlier: earlier.sort((a, b) => b.item.at - a.item.at),
  };
}

/** A row's time at `now`: `12m` or `3h` within a day, else `Nov 27 14:05`. */
export function rowTime(at: number, now: number): string {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes}m`;
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)}h`;
  const date = new Date(at);
  return `${date.toLocaleDateString([], { month: "short", day: "numeric" })} ${date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false })}`;
}

/** The day an earlier row falls under, at `now`: Today, Yesterday, or its date. */
export function dayLabel(at: number, now: number): string {
  const day = (time: number) => new Date(time).toDateString();
  if (day(at) === day(now)) return "Today";
  if (day(at) === day(now - 24 * 60 * 60 * 1000)) return "Yesterday";
  return new Date(at).toLocaleDateString([], { month: "short", day: "numeric" });
}
