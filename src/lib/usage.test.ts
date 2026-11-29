import { describe, expect, it } from "vitest";
import { hasReset, isStale, level, pace, readKeptUsage, readUsage, STALE_MS, toldAgo, untilReset, usageTip, WINDOW_MS } from "$lib/usage";

describe("Claude's usage (F51)", () => {
  it("reads both limits, resets in Unix seconds or as dates", () => {
    const usage = readUsage({ five_hour: { used_percentage: 42.5, resets_at: 1_800_000_000 }, seven_day: { used_percentage: 18, resets_at: "2026-12-01T00:00:00Z" } }, 7);
    expect(usage).toEqual({ fiveHour: { usedPercent: 42.5, resetsAt: 1_800_000_000_000 }, sevenDay: { usedPercent: 18, resetsAt: Date.parse("2026-12-01T00:00:00Z") }, at: 7 });
  });

  it("is nothing without a limit", () => {
    expect(readUsage(null, 1)).toBeNull();
    expect(readUsage({ five_hour: { resets_at: 1 } }, 1)).toBeNull();
    expect(readUsage({ seven_day: { used_percentage: 3 } }, 1)?.fiveHour).toBeNull();
  });

  it("reads back what was kept", () => {
    const usage = readUsage({ five_hour: { used_percentage: 1 } }, 2);
    expect(readKeptUsage(JSON.parse(JSON.stringify(usage)))).toEqual(usage);
    expect(readKeptUsage({ at: "x" })).toBeNull();
  });

  it("warms up from 70% and is hot from 90%", () => {
    expect([level(10), level(70), level(89.9), level(90)]).toEqual(["calm", "warm", "warm", "hot"]);
  });

  it("tells how long until a reset, in minutes, hours or days", () => {
    const minute = 60_000;
    expect(untilReset(45 * minute, 0)).toBe("45m");
    expect(untilReset((2 * 60 + 13) * minute, 0)).toBe("2h 13m");
    expect(untilReset((4 * 24 + 6) * 60 * minute + 30 * minute, 0)).toBe("4d 6h");
    expect(untilReset(0, minute)).toBe("now");
  });

  it("tells how much of a window has passed, for the pace mark", () => {
    const hour = 3600_000;
    expect(pace({ usedPercent: 40, resetsAt: 3 * hour }, WINDOW_MS.fiveHour, 0)).toBe(40);
    expect(pace({ usedPercent: 40, resetsAt: 0 }, WINDOW_MS.fiveHour, hour)).toBe(100);
    expect(pace({ usedPercent: 40, resetsAt: null }, WINDOW_MS.fiveHour, 0)).toBeNull();
  });

  it("goes stale after a quarter of an hour, and unknown once reset", () => {
    const usage = readUsage({ five_hour: { used_percentage: 5, resets_at: 100 } }, 0)!;
    expect(isStale(usage, STALE_MS)).toBe(false);
    expect(isStale(usage, STALE_MS + 1)).toBe(true);
    expect(hasReset(usage.fiveHour!, 100_000)).toBe(true);
    expect(hasReset(usage.fiveHour!, 99_999)).toBe(false);
    expect([toldAgo(0, 30_000), toldAgo(0, 23 * 60_000), toldAgo(0, 2 * 3600_000)]).toEqual(["now", "23m ago", "2h ago"]);
  });

  it("writes its tooltip as a block per limit, with pace, then when it was updated", () => {
    const hour = 3600_000;
    const now = Date.parse("2026-11-29T10:00:00");
    const usage = readUsage({ five_hour: { used_percentage: 70, resets_at: (now + 2 * hour) / 1000 }, seven_day: { used_percentage: 10, resets_at: (now + 5 * 24 * hour) / 1000 } }, now - 20 * 60_000)!;
    const [five, week, updated] = usageTip(usage, now).split("\n\n");
    expect(five).toMatch(/^5-hour limit · 70% used\nResets .+, in 2h 0m · ahead of pace/);
    expect(week).toMatch(/^Weekly limit · 10% used\nResets \w{3} .+ · within pace$/);
    expect(updated).toBe("Updated 20m ago, waiting for an agent to report");
    expect(usageTip({ ...usage, fiveHour: { usedPercent: 5, resetsAt: now - hour } }, now)).toMatch(/^5-hour limit · reset at .+, not updated since/);
  });
});
