import { describe, expect, it } from "vitest";
import {
  ago,
  hookActivity,
  inWorkspace,
  markRead,
  notify,
  readNotices,
  removeNotice,
  removeTab,
  removeWorkspace,
  unread,
  type Notice,
} from "$lib/notifications";

function notice(terminal: string, kind: Notice["kind"], at: number, workspace = "/w/quas"): Notice {
  return { workspace, terminal, tab: `tab ${terminal}`, kind, at, read: false };
}

describe("what notifies (F47-1)", () => {
  it("is needing input and ending a turn, not a session starting or ending", () => {
    expect(hookActivity("PermissionRequest")).toBe("input");
    expect(hookActivity("Notification")).toBe("input");
    expect(hookActivity("Stop")).toBe("done");
    expect(hookActivity("StopFailure")).toBe("done");
    expect(hookActivity("UserPromptSubmit")).toBe("working");
    expect(hookActivity("PostToolUse")).toBe("working");
    expect(hookActivity("SessionStart")).toBeNull();
    expect(hookActivity("SessionEnd")).toBeNull();
  });
});

describe("keeping notifications (F47-2)", () => {
  const summary = (list: Notice[]) => list.map((each) => [each.terminal, each.at, each.read]);

  it("keeps every unread one, the latest first", () => {
    let list = notify([], notice("a", "input", 1));
    list = notify(list, notice("b", "done", 2));
    list = notify(list, notice("a", "done", 3));
    expect(summary(list)).toEqual([
      ["a", 3, false],
      ["b", 2, false],
      ["a", 1, false],
    ]);
  });

  it("keeps only a tab's latest read one", () => {
    let list = notify(notify([], notice("a", "input", 1)), notice("a", "done", 2));
    list = markRead(list, "a");
    expect(summary(list)).toEqual([["a", 2, true]]);
    list = notify(list, notice("a", "input", 3));
    expect(summary(list)).toEqual([
      ["a", 3, false],
      ["a", 2, true],
    ]);
    expect(summary(markRead(list, "a"))).toEqual([["a", 3, true]]);
  });

  it("removes one notification, leaving its tab's others", () => {
    const list = notify(notify([], notice("a", "input", 1)), notice("a", "done", 2));
    expect(summary(removeNotice(list, list[1]))).toEqual([["a", 2, false]]);
  });
});

describe("reading and removing (F47-4 to F47-6)", () => {
  const list = [notice("a", "input", 3), notice("b", "done", 2), notice("c", "done", 1, "/w/login")];

  it("reads a tab's notification and counts the unread", () => {
    const read = markRead(list, "a");
    expect(read[0].read).toBe(true);
    expect(unread(read)).toBe(2);
    // Nothing to read leaves the list as it was.
    expect(markRead(read, "a")).toBe(read);
  });

  it("removes a tab's notification, or a workspace's", () => {
    expect(removeTab(list, "b").map((each) => each.terminal)).toEqual(["a", "c"]);
    expect(removeWorkspace(list, "/w/quas").map((each) => each.terminal)).toEqual(["c"]);
  });

  it("lists a workspace's notifications newest first", () => {
    const mixed = [notice("b", "done", 2), notice("a", "input", 3)];
    expect(inWorkspace(mixed, "/w/quas").map((each) => each.terminal)).toEqual(["a", "b"]);
    expect(inWorkspace(mixed, "/w/login")).toEqual([]);
  });
});

describe("how long ago (F47-3)", () => {
  it("reads now, minutes, hours or days", () => {
    const minute = 60_000;
    expect(ago(1000, 30_000)).toBe("now");
    expect(ago(0, 3 * minute)).toBe("3m");
    expect(ago(0, 59 * minute + 59_000)).toBe("59m");
    expect(ago(0, 2 * 60 * minute)).toBe("2h");
    expect(ago(0, 4 * 24 * 60 * minute)).toBe("4d");
  });
});

describe("kept notifications (F47-6)", () => {
  it("reads back what was kept, leaving out anything malformed", () => {
    const kept = [notice("a", "input", 1), { workspace: "/w", terminal: "x" }, { ...notice("b", "done", 2), detail: "Tests pass." }, { ...notice("c", "done", 3), detail: 4 }];
    expect(readNotices(JSON.parse(JSON.stringify(kept))).map((each) => each.terminal)).toEqual(["a", "b"]);
    expect(readNotices(null)).toEqual([]);
    expect(readNotices({})).toEqual([]);
  });
});
