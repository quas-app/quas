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
