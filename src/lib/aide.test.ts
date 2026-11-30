import { describe, expect, it } from "vitest";
import { dayLabel, feed, itemKey, itemState, readComments, rowTime, sections, withComment } from "$lib/aide";
import type { Notice } from "$lib/notifications";

const notice = (at: number): Notice => ({ workspace: "/w/quas", terminal: "t", tab: "Claude Code", kind: "done", at, read: true });

describe("Aide's feed", () => {
  it("merges the notifications' history and Slack finds, newest first, each Slack message once", () => {
    const slack = [
      { at: "2026-11-27T01:03:09Z", place: "#dev", from: "Flora", summary: "Deploy Monday", why: "deadline", link: "https://x/p1" },
      { at: "2026-11-27T01:03:09Z", place: "#dev", from: "Flora", summary: "Deploy Monday", why: "deadline", link: "https://x/p1" },
    ];
    const items = feed([notice(Date.parse("2026-11-27T02:00:00Z")), { ...notice(1), dismissed: true }, notice(1)], slack);
    expect(items.map((item) => item.source)).toEqual(["agent", "slack", "agent"]);
  });
});

describe("comments on items", () => {
  it("keeps one per item, by its tab and time or its link", () => {
    const [agent, slack] = feed([notice(5)], [{ at: "2026-11-27T01:03:09Z", place: "#dev", from: "Flora", summary: "Deploy", why: "", link: "" }]).sort((a) => (a.source === "agent" ? -1 : 1));
    expect(itemKey(agent)).toBe("agent:t:5");
    expect(itemKey(slack)).toBe("slack:#dev|Flora|Deploy");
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
  const slack = (at: string, link: string) => ({ at, place: "#dev", from: "Flora", summary: "Deploy", why: "", link });

  it("puts what needs the user first, waiting longest first, and done reports a row a tab", () => {
    const items = feed(
      [report("a", "input", 5), report("b", "done", 7), report("b", "done", 9), report("c", "done", 8), report("a", "done", 3, { read: true })],
      [slack("1970-01-01T00:00:00.002Z", "https://x/1")],
    );
    const { needsYou, toReview, earlier } = sections(items, new Set(), new Set());
    expect(needsYou.map((row) => row.item.at)).toEqual([2, 5]);
    expect(toReview.map((row) => [row.item.at, row.older.length])).toEqual([
      [9, 1],
      [8, 0],
    ]);
    expect(earlier.map((row) => row.item.at)).toEqual([3]);
  });

  it("tells open, seen and dealt with apart", () => {
    const [item] = feed([], [slack("1970-01-01T00:00:00.002Z", "https://x/1")]);
    expect(itemState(item, new Set(), new Set())).toBe("open");
    expect(itemState(item, new Set(), new Set([itemKey(item)]))).toBe("seen");
    expect(itemState(item, new Set([itemKey(item)]), new Set())).toBe("resolved");
    const [answered] = feed([report("a", "input", 1, { read: true, resolved: true })], []);
    expect(itemState(answered, new Set(), new Set())).toBe("resolved");
    const [looked] = feed([report("a", "input", 1, { read: true })], []);
    expect(itemState(looked, new Set(), new Set())).toBe("seen");
  });

  it("writes times relative within a day and days for earlier rows", () => {
    const now = Date.parse("2026-11-29T12:00:00");
    expect([rowTime(now - 12 * 60_000, now), rowTime(now - 3 * 3600_000, now)]).toEqual(["12m", "3h"]);
    expect(rowTime(now - 3 * 24 * 3600_000, now)).toMatch(/\d{2}:\d{2}$/);
    expect([dayLabel(now - 3600_000, now), dayLabel(now - 24 * 3600_000, now)]).toEqual(["Today", "Yesterday"]);
  });
});
