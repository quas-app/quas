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
  toReviewIn,
  unreadOf,
  waiting,
  dealtWith,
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

describe("what the sidebar shows (F47-3)", () => {
  it("shows the agents blocked on the user, one card a tab, its latest", () => {
    let list = notify([], notice("a", "input", 1));
    list = notify(list, notice("b", "done", 2));
    list = notify(list, notice("a", "input", 3));
    list = notify(list, notice("c", "input", 4, "/w/login"));
    expect(summary(inWorkspace(list, "/w/quas"))).toEqual([["a", 3, false]]);
    expect(inWorkspace(list, "/w/login").map((each) => each.terminal)).toEqual(["c"]);
  });

  it("keeps a card once seen, until dealt with", () => {
    const list = markRead([notice("a", "input", 1)], "a");
    expect(summary(inWorkspace(list, "/w/quas"))).toEqual([["a", 1, true]]);
    expect(inWorkspace(resolveTab(list, "a"), "/w/quas")).toEqual([]);
  });

  it("marks a workspace with done work not yet seen", () => {
    const list = [notice("b", "done", 2)];
    expect(toReviewIn(list, "/w/quas")).toBe(true);
    expect(toReviewIn(markRead(list, "b"), "/w/quas")).toBe(false);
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

describe("dealing with notifications in every view (F47-4 to F47-6)", () => {
  const list = [notice("a", "input", 3), notice("b", "done", 2), notice("c", "done", 1, "/w/login")];

  it("marks a tab by its needing input until dealt with, its done until seen", () => {
    expect(unreadOf(list, "a")?.kind).toBe("input");
    expect(unreadOf(markRead(list, "a"), "a")?.kind).toBe("input");
    expect(unreadOf(markRead(list, "b"), "b")).toBeUndefined();
    expect(waiting(list)).toBe(1);
    expect(waiting(resolveTab(list, "a"))).toBe(0);
    // Nothing to read leaves the list as it was.
    const read = markRead(list, "a");
    expect(markRead(read, "a")).toBe(read);
  });

  it("deals with one, a workspace's or a closed tab's, kept in the history", () => {
    expect(dealtWith(removeNotice(list, list[0])[0])).toBe(true);
    expect(removeNotice(list, list[0]).length).toBe(3);
    expect(dealtWith(removeTab(list, "b")[1])).toBe(true);
    expect(clearWorkspace(list, "/w/quas").slice(0, 2).every(dealtWith)).toBe(true);
    expect(dealtWith(clearWorkspace(list, "/w/quas")[2])).toBe(false);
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
