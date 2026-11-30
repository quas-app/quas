import { describe, expect, it } from "vitest";
import { dayLabel, feed, itemKey, itemState, readComments, rowTime, sections, SOURCES, withComment } from "$lib/aide";
import type { Notice } from "$lib/notifications";

const notice = (at: number): Notice => ({ workspace: "/w/quas", terminal: "t", tab: "Claude Code", kind: "done", at, read: true });

describe("Aide's feed", () => {
  it("lists the notifications' history newest first, each report once", () => {
    const items = feed([notice(Date.parse("2026-11-27T02:00:00Z")), { ...notice(1), dismissed: true }, notice(1)]);
    expect(items.map((item) => [item.source, item.at])).toEqual([
      ["agent", Date.parse("2026-11-27T02:00:00Z")],
      ["agent", 1],
    ]);
  });
});

describe("comments on items", () => {
  it("keeps one per item, by its tab and time", () => {
    const [agent] = feed([notice(5)]);
    expect(itemKey(agent)).toBe("agent:t:5");
    let comments = withComment({}, "agent:t:5", "**Merge** before Monday");
    expect(comments).toEqual({ "agent:t:5": "**Merge** before Monday" });
    comments = withComment(comments, "agent:t:5", "  ");
    expect(comments).toEqual({});
    expect(readComments({ a: "x", b: 3 })).toEqual({ a: "x" });
    expect(readComments([])).toEqual({});
  });
});

describe("the list's sections (F50-10)", () => {
  const report = (terminal: string, kind: "input" | "done", at: number, extra: Partial<Notice> = {}): Notice => ({ workspace: "/w/quas", terminal, tab: terminal, kind, at, read: false, ...extra });

  it("puts what needs the user first, waiting longest first, and done reports a row a tab", () => {
    const items = feed([
      report("a", "input", 5),
      report("d", "input", 2),
      report("b", "done", 7),
      report("b", "done", 9),
      report("c", "done", 8),
      report("a", "done", 3, { read: true }),
    ]);
    const { needsYou, toReview, earlier } = sections(items);
    expect(needsYou.map((row) => row.item.at)).toEqual([2, 5]);
    expect(toReview.map((row) => [row.item.at, row.older.length])).toEqual([
      [9, 1],
      [8, 0],
    ]);
    expect(earlier.map((row) => row.item.at)).toEqual([3]);
  });

  it("tells open, seen and dealt with apart", () => {
    const [waiting] = feed([report("a", "input", 1)]);
    expect(itemState(waiting)).toBe("open");
    const [answered] = feed([report("a", "input", 1, { read: true, resolved: true })]);
    expect(itemState(answered)).toBe("resolved");
    const [looked] = feed([report("a", "input", 1, { read: true })]);
    expect(itemState(looked)).toBe("seen");
  });

  it("writes times relative within a day and days for earlier rows", () => {
    const now = Date.parse("2026-11-29T12:00:00");
    expect([rowTime(now - 12 * 60_000, now), rowTime(now - 3 * 3600_000, now)]).toEqual(["12m", "3h"]);
    expect(rowTime(now - 3 * 24 * 3600_000, now)).toMatch(/\d{2}:\d{2}$/);
    expect([dayLabel(now - 3600_000, now), dayLabel(now - 24 * 3600_000, now)]).toEqual(["Today", "Yesterday"]);
  });
});

describe("sources", () => {
  it("gives each source its own glyph and name", () => {
    const shown = Object.values(SOURCES);
    expect(new Set(shown.map((source) => source.glyph)).size).toBe(shown.length);
    expect(SOURCES.agent).toEqual({ glyph: "✱", name: "Agent" });
  });
});
