import { describe, expect, it } from "vitest";
import { placeTip } from "$lib/tooltip";

describe("where a tooltip goes (F33-9)", () => {
  const viewport = { width: 800, height: 600 };
  const size = { width: 100, height: 24 };

  it("goes below its element, centered", () => {
    expect(placeTip({ left: 100, top: 10, bottom: 30, width: 40 }, size, viewport)).toEqual({ left: 70, top: 36 });
  });

  it("goes above when there is no room below", () => {
    expect(placeTip({ left: 100, top: 570, bottom: 590, width: 40 }, size, viewport).top).toBe(540);
  });

  it("stays inside the window at its edges", () => {
    expect(placeTip({ left: 0, top: 10, bottom: 30, width: 10 }, size, viewport).left).toBe(4);
    expect(placeTip({ left: 790, top: 10, bottom: 30, width: 10 }, size, viewport).left).toBe(696);
  });
});
