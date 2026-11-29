import { describe, expect, it } from "vitest";
import { addAgentItem, AGENT_KEEP, feed, readAgentItems, tokens, usage, type AgentItem, type Run } from "$lib/aide";

const agent = (at: number): AgentItem => ({ source: "agent", at, workspace: "/w/quas", terminal: "t", tab: "Claude Code", kind: "done" });
const run = (at: number, extra: Partial<Run> = {}): Run => ({ at, source: "slack", found: 1, error: null, duration_ms: 1000, turns: 2, cost_usd: 0.02, input_tokens: 10, output_tokens: 100, cache_read_tokens: 1000, cache_write_tokens: 50, ...extra });

describe("Aide's feed", () => {
  it("merges agent reports and Slack finds, newest first, each Slack message once", () => {
    const slack = [
      { at: "2026-11-27T01:03:09Z", place: "#dev", from: "Flora", summary: "Deploy Monday", why: "deadline", link: "https://x/p1" },
      { at: "2026-11-27T01:03:09Z", place: "#dev", from: "Flora", summary: "Deploy Monday", why: "deadline", link: "https://x/p1" },
    ];
    const items = feed([agent(Date.parse("2026-11-27T02:00:00Z"))], slack);
    expect(items.map((item) => item.source)).toEqual(["agent", "slack"]);
  });

  it("keeps the latest agent reports only", () => {
    let items: AgentItem[] = [];
    for (let at = 0; at < AGENT_KEEP + 5; at++) items = addAgentItem(items, agent(at));
    expect(items.length).toBe(AGENT_KEEP);
    expect(items[0].at).toBe(5);
  });

  it("reads back kept reports, leaving out the malformed", () => {
    expect(readAgentItems([agent(1), { source: "agent" }, null]).length).toBe(1);
    expect(readAgentItems("x")).toEqual([]);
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
