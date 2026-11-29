/**
 * Aide (experimental): what it gathers that may need the user, from the
 * agents' reports, which it shares with the notifications (F47), and from
 * Slack, as one feed, and what its Slack runs cost. Plain data and
 * functions, tested without a page.
 */

import type { Notice } from "$lib/notifications";

/** An agent's report, from the notifications' history (F47). */
export type AgentItem = Notice & { source: "agent" };

/** What a Slack run found, as the app keeps it. */
export type SlackFound = { at: string; place: string; from: string; summary: string; why: string; link: string };
export type SlackItem = Omit<SlackFound, "at"> & { source: "slack"; at: number };

/** One Slack run, as the app keeps it. */
export type Run = {
  /** Unix seconds. */
  at: number;
  source: string;
  found: number;
  error: string | null;
  duration_ms: number;
  turns: number;
  cost_usd: number;
  input_tokens: number;
  output_tokens: number;
  cache_read_tokens: number;
  cache_write_tokens: number;
};

export type FeedItem = AgentItem | SlackItem;

/** One feed, newest first; each report, and each Slack message (by link, else by text), once. */
export function feed(notices: Notice[], slack: SlackFound[]): FeedItem[] {
  // A report is in the page and the kept history at once while a page of history loads.
  const reports = new Set<string>();
  const agent: AgentItem[] = [];
  for (const notice of notices) {
    const key = `${notice.terminal}:${notice.at}`;
    if (reports.has(key)) continue;
    reports.add(key);
    agent.push({ ...notice, source: "agent" });
  }
  const seen = new Set<string>();
  const fromSlack: SlackItem[] = [];
  for (const found of slack) {
    const key = found.link || `${found.place}|${found.from}|${found.summary}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const at = Date.parse(found.at);
    fromSlack.push({ ...found, source: "slack", at: Number.isNaN(at) ? 0 : at });
  }
  return [...agent, ...fromSlack].sort((a, b) => b.at - a.at);
}

/** The key an item's comment is kept under: an agent's report by its tab and time, a message by its link, else its text. */
export function itemKey(item: FeedItem): string {
  if (item.source === "agent") return `agent:${item.terminal}:${item.at}`;
  return `slack:${item.link || `${item.place}|${item.from}|${item.summary}`}`;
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

/** What the runs since `since` (Unix seconds) cost, in all. */
export function usage(runs: Run[], since: number) {
  const counted = runs.filter((run) => run.at >= since);
  const sum = (pick: (run: Run) => number) => counted.reduce((total, run) => total + pick(run), 0);
  return {
    runs: counted.length,
    failed: counted.filter((run) => run.error).length,
    found: sum((run) => run.found),
    costUsd: sum((run) => run.cost_usd),
    inputTokens: sum((run) => run.input_tokens + run.cache_read_tokens + run.cache_write_tokens),
    outputTokens: sum((run) => run.output_tokens),
  };
}

/** A token count in short: 950, 12.3k, 1.2M. */
export function tokens(count: number): string {
  if (count < 1000) return String(count);
  if (count < 1_000_000) return `${(count / 1000).toFixed(1)}k`;
  return `${(count / 1_000_000).toFixed(1)}M`;
}
