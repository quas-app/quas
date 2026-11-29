import { describe, expect, it } from "vitest";
import { level, readKeptUsage, readUsage, untilReset } from "$lib/usage";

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
});
