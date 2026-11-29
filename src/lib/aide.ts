/**
 * Aide (experimental): what it gathers that may need the user, from the
 * agents' reports and from Slack, as one feed, and what its Slack runs cost.
 * Plain data and functions, tested without a page.
 */

/** An agent's report, kept as it arrived. */
export type AgentItem = {
  source: "agent";
  /** Milliseconds since the epoch. */
  at: number;
  workspace: string;
  terminal: string;
  tab: string;
  kind: "input" | "done";
  /** Its first line. */
  detail?: string;
  /** All of it, for the preview. */
  text?: string;
};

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

/** How many agent reports are kept. */
export const AGENT_KEEP = 300;

/** The agent reports with `item` added, the newest last, up to AGENT_KEEP. */
export function addAgentItem(items: AgentItem[], item: AgentItem): AgentItem[] {
  return [...items, item].slice(-AGENT_KEEP);
}

/** One feed, newest first; Slack items found twice (by link, else by text) once. */
export function feed(agent: AgentItem[], slack: SlackFound[]): FeedItem[] {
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

/** Agent reports as kept, leaving out any that are malformed. */
export function readAgentItems(value: unknown): AgentItem[] {
  if (!Array.isArray(value)) return [];
  return value.filter(
    (item): item is AgentItem =>
      typeof item === "object" &&
      item !== null &&
      item.source === "agent" &&
      typeof item.at === "number" &&
      typeof item.workspace === "string" &&
      typeof item.terminal === "string" &&
      typeof item.tab === "string" &&
      (item.kind === "input" || item.kind === "done"),
  );
}

/** A token count in short: 950, 12.3k, 1.2M. */
export function tokens(count: number): string {
  if (count < 1000) return String(count);
  if (count < 1_000_000) return `${(count / 1000).toFixed(1)}k`;
  return `${(count / 1_000_000).toFixed(1)}M`;
}
