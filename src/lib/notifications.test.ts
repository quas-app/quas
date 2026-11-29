import { describe, expect, it } from "vitest";
import {
  ago,
  clearWorkspace,
  HISTORY_KEEP,
  hookActivity,
  inWorkspace,
  markRead,
  notify,
  notifyLeaving,
  readNotices,
  removeNotice,
  removeTab,
  resolveNotice,
  resolveTab,
  removeWorkspace,
  unread,
  unreadOf,
  withOldReports,
  type Notice,
} from "$lib/notifications";

function notice(terminal: string, kind: Notice["kind"], at: number, workspace = "/w/quas"): Notice {
  return { workspace, terminal, tab: `tab ${terminal}`, kind, at, read: false };
}

const summary = (list: Notice[]) => list.map((each) => [each.terminal, each.at, each.read]);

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

describe("what the sidebar shows (F47-2, F47-3)", () => {
  it("shows every unread one, the latest first", () => {
    let list = notify([], notice("a", "input", 1));
    list = notify(list, notice("b", "done", 2));
    list = notify(list, notice("a", "done", 3));
    expect(summary(inWorkspace(list, "/w/quas"))).toEqual([
      ["a", 3, false],
      ["b", 2, false],
      ["a", 1, false],
    ]);
  });

  it("shows only a tab's latest read one, while the history keeps all", () => {
    let list = notify(notify([], notice("a", "input", 1)), notice("a", "done", 2));
    list = markRead(list, "a");
    expect(summary(inWorkspace(list, "/w/quas"))).toEqual([["a", 2, true]]);
    expect(list.length).toBe(2);
    list = notify(list, notice("a", "input", 3));
    expect(summary(inWorkspace(list, "/w/quas"))).toEqual([
      ["a", 3, false],
      ["a", 2, true],
    ]);
  });

  it("lists a workspace's notifications only", () => {
    const mixed = [notice("b", "done", 2), notice("a", "input", 3)];
    expect(inWorkspace(mixed, "/w/quas").map((each) => each.terminal)).toEqual(["a", "b"]);
    expect(inWorkspace(mixed, "/w/login")).toEqual([]);
  });
});

describe("keeping the history (F47-6, F50-4)", () => {
  it("keeps the newest, and every unread one past them", () => {
    let list: Notice[] = [notice("old", "input", 0)];
    for (let at = 1; at <= HISTORY_KEEP + 5; at++) list = notify(list, { ...notice("a", "done", at), read: true });
    expect(list.length).toBe(HISTORY_KEEP + 1);
    expect(list.at(-1)?.terminal).toBe("old");
  });

  it("hands what leaves the page over to the kept history", () => {
    let list: Notice[] = [];
    for (let at = 1; at <= HISTORY_KEEP; at++) list = notify(list, { ...notice("a", "done", at), read: true });
    // An unread one comes on top of those kept; a read one pushes the oldest out.
    expect(notifyLeaving(list, notice("b", "input", HISTORY_KEEP + 1))[1]).toEqual([]);
    const [kept, left] = notifyLeaving(list, { ...notice("b", "done", HISTORY_KEEP + 1), read: true });
    expect(kept.length).toBe(HISTORY_KEEP);
    expect(left.map((each) => each.at)).toEqual([1]);
  });

  it("adds what Aide kept apart, read and put away, each once", () => {
    const old = [
      { source: "agent", at: 5, workspace: "/w/quas", terminal: "a", tab: "A", kind: "done", text: "Tests pass." },
      { source: "agent", at: 1, workspace: "/w/quas", terminal: "a", tab: "A", kind: "input" },
      { source: "agent" },
    ];
    const list = withOldReports([notice("a", "input", 1)], old);
    expect(list.map((each) => [each.at, each.read, !!each.dismissed])).toEqual([
      [5, true, true],
      [1, false, false],
    ]);
    expect(list[0]).not.toHaveProperty("source");
    expect(withOldReports(list, null)).toBe(list);
  });
});

describe("reading and putting away (F47-4 to F47-6)", () => {
  const list = [notice("a", "input", 3), notice("b", "done", 2), notice("c", "done", 1, "/w/login")];

  it("reads a tab's notification and counts the unread", () => {
    const read = markRead(list, "a");
    expect(read[0].read).toBe(true);
    expect(unread(read)).toBe(2);
    expect(unreadOf(read, "a")).toBeUndefined();
    expect(unreadOf(read, "b")?.at).toBe(2);
    // Nothing to read leaves the list as it was.
    expect(markRead(read, "a")).toBe(read);
  });

  it("puts away one, a closed tab's or a workspace's, out of the sidebar but kept", () => {
    expect(inWorkspace(removeNotice(list, list[0]), "/w/quas").map((each) => each.terminal)).toEqual(["b"]);
    expect(removeNotice(list, list[0]).length).toBe(3);
    expect(unread(removeTab(list, "b"))).toBe(2);
    expect(inWorkspace(clearWorkspace(list, "/w/quas"), "/w/quas")).toEqual([]);
    expect(removeWorkspace(list, "/w/quas").map((each) => each.terminal)).toEqual(["c"]);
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

describe("dealing with notifications (F50-10)", () => {
  it("resolves a tab's when its agent works again, and one by hand, and back", () => {
    const list = [notice("a", "input", 2), notice("a", "done", 1), notice("b", "input", 3)];
    expect(resolveTab(list, "a").map((each) => !!each.resolved)).toEqual([true, true, false]);
    expect(resolveTab(resolveTab(list, "a"), "a")).toEqual(resolveTab(list, "a"));
    const one = resolveNotice(list, list[2]);
    expect(one[2]).toMatchObject({ resolved: true, read: true });
    expect(resolveNotice(one, one[2], false)[2].resolved).toBe(false);
  });
});
