import { describe, expect, it } from "vitest";
import { feed, itemKey, readComments, tokens, usage, withComment, type Run } from "$lib/aide";
import type { Notice } from "$lib/notifications";

const notice = (at: number): Notice => ({ workspace: "/w/quas", terminal: "t", tab: "Claude Code", kind: "done", at, read: true });
const run = (at: number, extra: Partial<Run> = {}): Run => ({ at, source: "slack", found: 1, error: null, duration_ms: 1000, turns: 2, cost_usd: 0.02, input_tokens: 10, output_tokens: 100, cache_read_tokens: 1000, cache_write_tokens: 50, ...extra });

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

describe("what Slack runs cost", () => {
  it("adds up the runs since a time, cache reads counted as input", () => {
    const total = usage([run(10), run(20, { error: "limit", found: 0 }), run(30)], 20);
    expect(total).toMatchObject({ runs: 2, failed: 1, found: 1, inputTokens: 2120, outputTokens: 200 });
    expect(total.costUsd).toBeCloseTo(0.04);
    expect([tokens(950), tokens(12_345), tokens(1_234_567)]).toEqual(["950", "12.3k", "1.2M"]);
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
