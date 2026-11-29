/**
 * Claude's usage limits (F51), as Claude Code gives its status line: how
 * much of the five-hour and the weekly limit is used, and when each resets.
 */

export type Limit = { usedPercent: number; resetsAt: number | null };
export type Usage = { fiveHour: Limit | null; sevenDay: Limit | null; at: number };

/** A limit as Claude Code writes it, its reset in Unix seconds or as a date. */
function limit(value: unknown): Limit | null {
  if (typeof value !== "object" || value === null) return null;
  const { used_percentage: used, resets_at: resets } = value as Record<string, unknown>;
  if (typeof used !== "number") return null;
  const resetsAt = typeof resets === "number" ? resets * 1000 : typeof resets === "string" && !Number.isNaN(Date.parse(resets)) ? Date.parse(resets) : null;
  return { usedPercent: used, resetsAt };
}

/** Usage from the `rate_limits` Claude Code passes, received at `at`; null when it has neither limit. */
export function readUsage(limits: unknown, at: number): Usage | null {
  if (typeof limits !== "object" || limits === null) return null;
  const { five_hour: fiveHour, seven_day: sevenDay } = limits as Record<string, unknown>;
  const usage = { fiveHour: limit(fiveHour), sevenDay: limit(sevenDay), at };
  return usage.fiveHour || usage.sevenDay ? usage : null;
}

/** Usage as kept, or null when it is not. */
export function readKeptUsage(value: unknown): Usage | null {
  if (typeof value !== "object" || value === null) return null;
  const { fiveHour, sevenDay, at } = value as Record<string, unknown>;
  const valid = (limit: unknown) => limit === null || (typeof limit === "object" && typeof (limit as Limit).usedPercent === "number");
  return typeof at === "number" && valid(fiveHour) && valid(sevenDay) ? (value as Usage) : null;
}

/** How pressing a limit is: under 70% calm, then warm, from 90% hot. */
export function level(percent: number): "calm" | "warm" | "hot" {
  return percent >= 90 ? "hot" : percent >= 70 ? "warm" : "calm";
}

/** How long until a limit resets, at `now`: `45m`, `2h 13m` or `4d 6h`; `now` once it has. */
export function untilReset(at: number, now: number): string {
  const minutes = Math.max(0, Math.floor((at - now) / 60_000));
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ${minutes % 60}m`;
  return `${Math.floor(hours / 24)}d ${hours % 24}h`;
}

/** How long each limit's window lasts, in milliseconds. */
export const WINDOW_MS = { fiveHour: 5 * 60 * 60 * 1000, sevenDay: 7 * 24 * 60 * 60 * 1000 };

/** How much of a limit's window has passed at `now`, as a percent; null without a reset. */
export function pace(limit: Limit, windowMs: number, now: number): number | null {
  if (limit.resetsAt === null) return null;
  const left = Math.min(Math.max(limit.resetsAt - now, 0), windowMs);
  return Math.round((1 - left / windowMs) * 100);
}

/** How long after which usage no agent told again is shown as stale. */
export const STALE_MS = 15 * 60 * 1000;

/** Whether usage was last told longer than STALE_MS before `now`. */
export function isStale(usage: Usage, now: number): boolean {
  return now - usage.at > STALE_MS;
}

/** Whether a limit's window has reset since it was told, so its use is unknown. */
export function hasReset(limit: Limit, now: number): boolean {
  return limit.resetsAt !== null && limit.resetsAt <= now;
}

/** How long ago `at` was at `now`, short: `now`, `23m ago`, `2h ago`. */
export function toldAgo(at: number, now: number): string {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes}m ago`;
  return `${Math.floor(minutes / 60)}h ago`;
}

/** A time at `now`: the clock within a day, else with its weekday. */
function clock(at: number, now: number): string {
  const date = new Date(at);
  const time = date.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  return Math.abs(at - now) < 24 * 60 * 60 * 1000 ? time : `${date.toLocaleDateString([], { weekday: "short" })} ${time}`;
}

/**
 * The usage's tooltip at `now`, a block per limit and when it was updated:
 *
 *     5-hour limit · 42% used
 *     Resets 3:40 PM, in 2h 13m · ahead of pace
 */
export function usageTip(usage: Usage, now: number): string {
  const block = (name: string, limit: Limit | null, windowMs: number) => {
    if (!limit) return null;
    if (hasReset(limit, now)) return `${name} · reset at ${clock(limit.resetsAt!, now)}, not updated since`;
    const head = `${name} · ${Math.round(limit.usedPercent)}% used`;
    if (limit.resetsAt === null) return head;
    const passed = pace(limit, windowMs, now);
    const ahead = passed !== null && limit.usedPercent > passed;
    return `${head}\nResets ${clock(limit.resetsAt, now)}, in ${untilReset(limit.resetsAt, now)} · ${ahead ? "ahead of pace, may run out before" : "within pace"}`;
  };
  const updated = `Updated ${toldAgo(usage.at, now)}${isStale(usage, now) ? ", waiting for an agent to report" : ""}`;
  return [block("5-hour limit", usage.fiveHour, WINDOW_MS.fiveHour), block("Weekly limit", usage.sevenDay, WINDOW_MS.sevenDay), updated].filter(Boolean).join("\n\n");
}
