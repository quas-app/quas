import { describe, expect, it } from "vitest";
import { stepSwitch } from "$lib/switcher";

describe("walking the recent order (F7-5)", () => {
  it("goes one further back on each ⌃Tab, wrapping around, and forward on ⌃⇧Tab", () => {
    let walk = stepSwitch(null, "retry", 3, 1);
    expect(walk.index).toBe(1);
    walk = stepSwitch(walk, "retry", 3, 1);
    expect(walk.index).toBe(2);
    walk = stepSwitch(walk, "retry", 3, 1);
    expect(walk.index).toBe(0);
    walk = stepSwitch(walk, "retry", 3, -1);
    expect(walk.index).toBe(2);
  });

  it("starts over in another workspace", () => {
    const walk = stepSwitch(stepSwitch(null, "retry", 3, 1), "login", 3, 1);
    expect(walk).toEqual({ entry: "login", index: 1, presses: 1, listed: false });
  });
});

describe("the recent tabs list (F21-1)", () => {
  it("is left to the timer on the first press", () => {
    expect(stepSwitch(null, "retry", 3, 1).listed).toBe(false);
    expect(stepSwitch(null, "retry", 3, -1).listed).toBe(false);
  });

  it("opens at once on the second press, and stays open", () => {
    const second = stepSwitch(stepSwitch(null, "retry", 3, 1), "retry", 3, -1);
    expect(second.listed).toBe(true);
    expect(stepSwitch(second, "retry", 3, 1).listed).toBe(true);
  });

  it("stays open once the timer opened it", () => {
    const first = { ...stepSwitch(null, "retry", 3, 1), listed: true };
    expect(stepSwitch(first, "retry", 3, 1).listed).toBe(true);
  });
});
