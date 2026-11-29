import { describe, expect, it } from "vitest";
import {
  activate,
  addTab,
  arrangeKept,
  nameProblem,
  changedFontSize,
  keepTabs,
  keptTabByKey,
  readKeptTabs,
  cycleTarget,
  emptyTabs,
  focusedGroup,
  moveActive,
  moveActiveToGroup,
  sendActiveTo,
  placeTab,
  splitOff,
  removeTab,
  renameTab,
  tabLabel,
  tabTitle,
  type Tabs,
} from "$lib/tabs";

/** A workspace with tabs 1, 2, 3 in the left group, 3 active. */
function three(): Tabs {
  const state = emptyTabs();
  addTab(state, 1, "Claude Code");
  addTab(state, 2, "Terminal");
  addTab(state, 3, "Terminal");
  return state;
}

/** Each group's tab ids, in order. */
function groups(state: Tabs): [number[], number[]] {
  return [
    state.tabs.filter((tab) => tab.group === 0).map((tab) => tab.id),
    state.tabs.filter((tab) => tab.group === 1).map((tab) => tab.id),
  ];
}

describe("titles (F8)", () => {
  it("numbers tabs with the same name, reusing freed numbers", () => {
    const state = three();
    expect(state.tabs.map((tab) => tab.name)).toEqual(["Claude Code", "Terminal", "Terminal 2"]);
    removeTab(state, 2);
    expect(tabTitle("Terminal", state.tabs)).toBe("Terminal");
    expect(tabTitle("Terminal 2", state.tabs)).toBe("Terminal 2 2");
  });
});

describe("unique labels within a workspace (F36)", () => {
  it("refuses a name another tab shows, leaving the tab as it was", () => {
    const state = three();
    renameTab(state, 2, "server");
    expect(nameProblem(state, 3, " server ")).toBe("Another tab is named server");
    expect(renameTab(state, 3, "server")).toBe(false);
    expect(state.tabs.map(tabLabel)).toEqual(["Claude Code", "server", "Terminal 2"]);
    expect(nameProblem(state, 1, "Terminal 2")).toBeDefined();
    expect(nameProblem(state, 2, "server")).toBeUndefined();
  });

  it("leaves the name as it was for an empty one, which is no problem to show", () => {
    const state = three();
    expect(nameProblem(state, 3, "   ")).toBeUndefined();
    expect(renameTab(state, 3, "")).toBe(false);
    expect(tabLabel(state.tabs[2])).toBe("Terminal 2");
  });

  it("numbers an automatic title another tab's name has taken", () => {
    const state = emptyTabs();
    addTab(state, 1, "Terminal");
    renameTab(state, 1, "matrix");
    addTab(state, 2, "matrix");
    expect(state.tabs.map(tabLabel)).toEqual(["matrix", "matrix 2"]);
  });

  it("keeps a tab's own name when it is set again", () => {
    const state = three();
    renameTab(state, 3, "logs");
    renameTab(state, 3, "logs");
    expect(tabLabel(state.tabs[2])).toBe("logs");
  });
});

describe("renaming (F18)", () => {
  it("shows a trimmed name instead of the title", () => {
    const state = three();
    renameTab(state, 3, "  dev server ");
    expect(state.tabs.map(tabLabel)).toEqual(["Claude Code", "Terminal", "dev server"]);
  });

  it("frees the renamed tab's number for new tabs", () => {
    const state = three();
    renameTab(state, 3, "dev server");
    addTab(state, 4, "Terminal");
    expect(tabLabel(state.tabs[3])).toBe("Terminal 2");
  });


  it("keeps the name when the tab moves between groups", () => {
    const state = three();
    renameTab(state, 3, "logs");
    moveActiveToGroup(state, 1);
    moveActiveToGroup(state, 0);
    expect(tabLabel(state.tabs.find((tab) => tab.id === 3)!)).toBe("logs");
  });

  it("ignores an unknown tab", () => {
    expect(renameTab(three(), 9, "x")).toBe(false);
  });

  it("keeps a name confirmed unchanged, its number taken", () => {
    const state = three();
    renameTab(state, 3, "Terminal 2");
    addTab(state, 4, "Terminal");
    expect(state.tabs.map(tabLabel)).toEqual(["Claude Code", "Terminal", "Terminal 2", "Terminal 3"]);
  });
});

describe("adding and activating (F7)", () => {
  it("makes a new tab active and shown, and most recent", () => {
    const state = three();
    expect(state.active).toBe(3);
    expect(state.shown).toEqual([3, null]);
    expect(state.recent).toEqual([3, 2, 1]);
  });

  it("can activate without changing the recent order, for ⌃Tab", () => {
    const state = three();
    activate(state, 1, false);
    expect(state.active).toBe(1);
    expect(state.recent).toEqual([3, 2, 1]);
    activate(state, 1);
    expect(state.recent).toEqual([1, 3, 2]);
  });

  it("ignores tabs that do not exist", () => {
    const state = three();
    expect(activate(state, 9)).toBe(false);
    expect(removeTab(state, 9)).toBe(false);
    expect(state.active).toBe(3);
  });
});

describe("removing (F7-2)", () => {
  it("activates the next tab, or the previous at the end", () => {
    const state = three();
    activate(state, 2);
    removeTab(state, 2);
    expect(state.active).toBe(3);
    removeTab(state, 3);
    expect(state.active).toBe(1);
    removeTab(state, 1);
    expect(state.active).toBeNull();
    expect(state.shown).toEqual([null, null]);
  });

  it("keeps the active tab when another one closes", () => {
    const state = three();
    removeTab(state, 1);
    expect(state.active).toBe(3);
    expect(state.recent).toEqual([3, 2]);
  });
});

describe("cycling (F7, F15)", () => {
  it("wraps around in both directions", () => {
    const state = three();
    expect(cycleTarget(state, 1)).toBe(1);
    expect(cycleTarget(state, -1)).toBe(2);
    expect(cycleTarget(emptyTabs(), 1)).toBeNull();
  });

  it("goes through the left group, then the right one", () => {
    const state = three();
    activate(state, 1);
    moveActiveToGroup(state, 1);
    // Left: 2, 3. Right: 1.
    activate(state, 3);
    expect(cycleTarget(state, 1)).toBe(1);
    activate(state, 1);
    expect(cycleTarget(state, 1)).toBe(2);
  });
});

describe("tab groups (F17)", () => {
  it("moves the active tab to a new right group", () => {
    const state = three();
    activate(state, 2);
    expect(moveActiveToGroup(state, 1)).toBe(true);
    expect(groups(state)).toEqual([[1, 3], [2]]);
    expect(state.active).toBe(2);
    expect(focusedGroup(state)).toBe(1);
    // The left group shows its most recently used other tab.
    expect(state.shown).toEqual([3, 2]);
  });

  it("does nothing when the tab is already in that group", () => {
    const state = three();
    expect(moveActiveToGroup(state, 0)).toBe(false);
    expect(groups(state)).toEqual([[1, 2, 3], []]);
  });

  it("drops the right group when its last tab moves back", () => {
    const state = three();
    moveActiveToGroup(state, 1);
    moveActiveToGroup(state, 0);
    expect(groups(state)).toEqual([[1, 2, 3], []]);
    expect(state.shown).toEqual([3, null]);
  });

  it("makes the right group the left one when the left empties", () => {
    const state = emptyTabs();
    addTab(state, 1, "Terminal");
    addTab(state, 2, "Terminal");
    moveActiveToGroup(state, 1);
    activate(state, 1);
    moveActiveToGroup(state, 1);
    // 1 went first in the right group, then became the left group with 2.
    expect(groups(state)).toEqual([[1, 2], []]);
    expect(state.shown).toEqual([1, null]);
    expect(state.active).toBe(1);
  });

  it("keeps a single tab where it is, as one group", () => {
    const state = emptyTabs();
    addTab(state, 1, "Terminal");
    moveActiveToGroup(state, 1);
    expect(groups(state)).toEqual([[1], []]);
    expect(state.shown).toEqual([1, null]);
  });

  it("opens tabs in the focused group, or the one asked for if it exists", () => {
    const state = three();
    moveActiveToGroup(state, 1);
    expect(addTab(state, 4, "Terminal")).toBe(1);
    expect(addTab(state, 5, "Terminal", 0)).toBe(0);
    expect(groups(state)).toEqual([[1, 2, 5], [3, 4]]);
    const single = emptyTabs();
    addTab(single, 1, "Terminal");
    expect(addTab(single, 2, "Terminal", 1)).toBe(0);
  });

  it("falls back to the other group when a group's last tab closes", () => {
    const state = three();
    moveActiveToGroup(state, 1);
    removeTab(state, 3);
    expect(groups(state)).toEqual([[1, 2], []]);
    expect(state.active).toBe(2);
    expect(state.shown).toEqual([2, null]);
  });

  it("keeps the other group's shown tab when the left empties", () => {
    const state = emptyTabs();
    addTab(state, 1, "Terminal");
    addTab(state, 2, "Terminal");
    addTab(state, 3, "Terminal");
    moveActiveToGroup(state, 1);
    activate(state, 2);
    moveActiveToGroup(state, 1);
    // Left: 1. Right: 2, 3 showing 2.
    activate(state, 1);
    removeTab(state, 1);
    expect(groups(state)).toEqual([[2, 3], []]);
    expect(state.shown).toEqual([2, null]);
    expect(state.active).toBe(2);
  });
});

describe("font sizes (F31)", () => {
  it("steps by a point within 8 to 32, and back to 13, which is not kept", () => {
    expect(changedFontSize(undefined, 1)).toBe(14);
    expect(changedFontSize(14, -1)).toBeUndefined();
    expect(changedFontSize(undefined, -1)).toBe(12);
    expect(changedFontSize(32, 1)).toBe(32);
    expect(changedFontSize(8, -1)).toBe(8);
    expect(changedFontSize(20, 0)).toBeUndefined();
  });
});

describe("keeping tabs across restarts (F20)", () => {
  /** Left: Claude Code (session s1), Terminal. Right: "dev server". Terminal active. */
  function arranged(): Tabs {
    const state = emptyTabs();
    addTab(state, 1, "Claude Code", undefined, "claude");
    state.tabs[0].session = "s1";
    addTab(state, 2, "Terminal");
    addTab(state, 3, "Terminal");
    renameTab(state, 3, "dev server");
    moveActiveToGroup(state, 1);
    activate(state, 2);
    return state;
  }

  /** Makes tabs from what was kept, as the page does, and arranges them. */
  function restore(kept: ReturnType<typeof keepTabs>): Tabs {
    const state = emptyTabs();
    const ids = kept.tabs.map((tab, index) => {
      addTab(state, 10 + index, tab.name, tab.group, tab.agent);
      return 10 + index;
    });
    arrangeKept(state, ids, kept);
    return state;
  }

  it("keeps what each tab runs, its group, name and session, and the active and shown tabs", () => {
    expect(keepTabs(arranged())).toEqual({
      tabs: [
        { name: "Claude Code", group: 0, agent: "claude", session: "s1" },
        { name: "Terminal", group: 0 },
        { name: "dev server", group: 1 },
      ],
      active: 1,
      shown: [1, 2],
    });
  });

  it("brings the tabs back as they were", () => {
    const state = restore(keepTabs(arranged()));
    expect(groups(state)).toEqual([[10, 11], [12]]);
    expect(state.tabs.map(tabLabel)).toEqual(["Claude Code", "Terminal", "dev server"]);
    expect(state.active).toBe(11);
    expect(state.shown).toEqual([11, 12]);
    expect(state.tabs[0].agent).toBe("claude");
  });

  it("keeps a tab's font size and brings it back, dropping sizes it cannot use (F31-2)", () => {
    const state = arranged();
    state.tabs[1].fontSize = 16;
    const kept = keepTabs(state);
    expect(kept.tabs[1].fontSize).toBe(16);
    expect(kept.tabs[0].fontSize).toBeUndefined();
    expect(restore(kept).tabs[1].fontSize).toBe(16);
    expect(readKeptTabs({ tabs: [{ base: "Terminal", group: 0, fontSize: 99 }] })?.tabs[0].fontSize).toBeUndefined();
  });

  it("keeps a tab's terminal key apart from its agent's session (F43)", () => {
    const state = arranged();
    state.tabs[0].terminal = "k1";
    state.tabs[0].session = "s2";
    const kept = readKeptTabs(JSON.parse(JSON.stringify(keepTabs(state))))!;
    expect(kept.tabs[0]).toMatchObject({ session: "s2", terminal: "k1" });
    expect(kept.tabs[1].terminal).toBeUndefined();
  });

  it("survives storage: JSON round trips, and rejects what it cannot use", () => {
    const kept = keepTabs(arranged());
    expect(readKeptTabs(JSON.parse(JSON.stringify(kept)))).toEqual(kept);
    expect(readKeptTabs(null)).toBeNull();
    expect(readKeptTabs({ tabs: [] })).toBeNull();
    expect(readKeptTabs({ tabs: [{ group: 0 }] })).toBeNull();
  });

  it("brings names back as they were, not numbered again (F20-8)", () => {
    // Left: Claude Code and a terminal opened second; right: the first terminal.
    const state = emptyTabs();
    addTab(state, 1, "Claude Code", undefined, "claude");
    addTab(state, 2, "Terminal");
    moveActiveToGroup(state, 1);
    activate(state, 1);
    addTab(state, 3, "Terminal", 0);
    expect(state.tabs.map(tabLabel)).toEqual(["Claude Code", "Terminal 2", "Terminal"]);

    const back = restore(readKeptTabs(JSON.parse(JSON.stringify(keepTabs(state))))!);
    expect(groups(back)).toEqual([[10, 11], [12]]);
    expect(back.tabs.map(tabLabel)).toEqual(["Claude Code", "Terminal 2", "Terminal"]);
    // A new terminal is numbered past them.
    addTab(back, 13, "Terminal");
    expect(tabLabel(back.tabs.find((tab) => tab.id === 13)!)).toBe("Terminal 3");
  });

  it("names tabs older versions kept by what they ran, numbered in order, without it (F20-8)", () => {
    const kept = readKeptTabs({
      tabs: [
        { base: "Mustafar", group: 1, session: "b" },
        { base: "Claude Code", group: 0, agent: "claude", name: "Claude Code" },
        { base: "Mustafar", group: 0, session: "a" },
      ],
    })!;
    expect(kept.tabs).toEqual([
      { name: "Claude Code", group: 0, agent: "claude" },
      { name: "Mustafar", group: 0, session: "a" },
      { name: "Mustafar 2", group: 1, session: "b" },
    ]);
    expect(JSON.stringify(kept)).not.toContain("base");
  });

  it("numbers clashing labels kept before they had to be unique (F36)", () => {
    const kept = readKeptTabs({
      tabs: [
        { base: "Terminal", group: 0, name: "server" },
        { base: "Terminal", group: 0, name: "server" },
        { base: "server", group: 0 },
      ],
    })!;
    expect(restore(kept).tabs.map(tabLabel)).toEqual(["server", "server 2", "server 3"]);
  });

  it("repairs odd kept states: no left group, positions out of range", () => {
    const kept = readKeptTabs({ tabs: [{ base: "Terminal", group: 1 }], active: 7, shown: [3, "x"] });
    expect(kept).toEqual({ tabs: [{ name: "Terminal", group: 0 }], active: null, shown: [null, null] });
    const state = restore(kept!);
    expect(state.active).toBe(10);
    expect(state.shown).toEqual([10, null]);
  });
});

describe("moving tabs with keys (F45)", () => {
  it("moves the active tab one place within its group", () => {
    const state = three();
    activate(state, 1);
    expect(moveActive(state, 1)).toBe(true);
    expect(groups(state)).toEqual([[2, 1, 3], []]);
    expect(moveActive(state, 1)).toBe(true);
    expect(groups(state)).toEqual([[2, 3, 1], []]);
    expect(moveActive(state, -1)).toBe(true);
    expect(groups(state)).toEqual([[2, 1, 3], []]);
    expect(state.active).toBe(1);
    expect(state.shown).toEqual([1, null]);
  });

  it("crosses to the other group from the end of its own", () => {
    const state = three();
    expect(moveActive(state, 1)).toBe(true);
    expect(groups(state)).toEqual([[1, 2], [3]]);
    expect(state.active).toBe(3);
    // The left group shows its most recently used other tab.
    expect(state.shown).toEqual([2, 3]);
    activate(state, 2);
    moveActive(state, 1);
    // Into the right group as its first tab.
    expect(groups(state)).toEqual([[1], [2, 3]]);
    expect(moveActive(state, -1)).toBe(true);
    expect(groups(state)).toEqual([[1, 2], [3]]);
    expect(state.shown).toEqual([2, 3]);
  });

  it("drops a group left empty", () => {
    const state = three();
    moveActive(state, 1);
    moveActive(state, -1);
    expect(groups(state)).toEqual([[1, 2, 3], []]);
    expect(state.shown).toEqual([3, null]);
  });

  it("does nothing at either end of two groups, or with a single tab", () => {
    const state = three();
    moveActive(state, 1);
    expect(moveActive(state, 1)).toBe(false);
    activate(state, 1);
    expect(moveActive(state, -1)).toBe(false);
    expect(groups(state)).toEqual([[1, 2], [3]]);
    const single = emptyTabs();
    addTab(single, 1, "Terminal");
    expect(moveActive(single, 1)).toBe(false);
    expect(moveActive(single, -1)).toBe(false);
    expect(groups(single)).toEqual([[1], []]);
  });

  it("leaves the first tab alone on the left, splitting a single group (F45-6)", () => {
    const state = three();
    activate(state, 2);
    activate(state, 1);
    expect(moveActive(state, -1)).toBe(true);
    expect(groups(state)).toEqual([[1], [2, 3]]);
    expect(state.active).toBe(1);
    // The right group shows the most recently used of the tabs that moved.
    expect(state.shown).toEqual([1, 2]);
    expect(moveActive(state, 1)).toBe(true);
    expect(groups(state)).toEqual([[1, 2, 3], []]);
    expect(state.active).toBe(1);
  });
});

describe("dragging tabs (F46)", () => {
  it("puts a tab at a place in its group, making it active", () => {
    const state = three();
    expect(placeTab(state, 1, 0, 2)).toBe(true);
    expect(groups(state)).toEqual([[2, 3, 1], []]);
    expect(state.active).toBe(1);
    expect(state.shown).toEqual([1, null]);
    expect(placeTab(state, 1, 0, 1)).toBe(true);
    expect(groups(state)).toEqual([[2, 1, 3], []]);
  });

  it("does nothing where the tab already is", () => {
    const state = three();
    activate(state, 1);
    expect(placeTab(state, 3, 0, 2)).toBe(false);
    expect(state.active).toBe(1);
    expect(placeTab(state, 3, 0, 9)).toBe(false);
  });

  it("moves a tab into the other group at a place, dropping a group left empty", () => {
    const state = three();
    moveActiveToGroup(state, 1);
    activate(state, 2);
    moveActiveToGroup(state, 1);
    // Left: 1. Right: 2, 3.
    expect(placeTab(state, 3, 0, 0)).toBe(true);
    expect(groups(state)).toEqual([[3, 1], [2]]);
    expect(state.shown).toEqual([3, 2]);
    expect(placeTab(state, 2, 0, 9)).toBe(true);
    expect(groups(state)).toEqual([[3, 1, 2], []]);
    expect(state.active).toBe(2);
  });

  it("makes a right group for a tab put there", () => {
    const state = three();
    activate(state, 2);
    activate(state, 1);
    expect(placeTab(state, 3, 1, 0)).toBe(true);
    expect(groups(state)).toEqual([[1, 2], [3]]);
    expect(state.shown).toEqual([1, 3]);
    expect(state.active).toBe(3);
  });

  it("splits a single group with the tab alone on either side", () => {
    const right = three();
    activate(right, 1);
    expect(splitOff(right, 2, 1)).toBe(true);
    expect(groups(right)).toEqual([[1, 3], [2]]);
    expect(right.active).toBe(2);
    expect(right.shown).toEqual([1, 2]);

    const left = three();
    activate(left, 1);
    expect(splitOff(left, 2, 0)).toBe(true);
    expect(groups(left)).toEqual([[2], [1, 3]]);
    expect(left.active).toBe(2);
    // The right group shows the most recently used of the others.
    expect(left.shown).toEqual([2, 1]);
  });

  it("splits nothing with two groups or a single tab", () => {
    const state = three();
    moveActiveToGroup(state, 1);
    expect(splitOff(state, 1, 0)).toBe(false);
    const single = emptyTabs();
    addTab(single, 1, "Terminal");
    expect(splitOff(single, 1, 1)).toBe(false);
    expect(splitOff(single, 1, 0)).toBe(false);
    expect(groups(single)).toEqual([[1], []]);
  });
});

describe("sending a tab straight to a group (F45-7)", () => {
  it("moves it to the other group, wherever it is in its own", () => {
    const state = three();
    activate(state, 1);
    expect(sendActiveTo(state, 1)).toBe(true);
    expect(groups(state)).toEqual([[2, 3], [1]]);
    expect(sendActiveTo(state, 1)).toBe(false);
    expect(sendActiveTo(state, 0)).toBe(true);
    expect(groups(state)).toEqual([[2, 3, 1], []]);
  });

  it("splits a single group with the tab alone on the left", () => {
    const state = three();
    activate(state, 2);
    expect(sendActiveTo(state, 0)).toBe(true);
    expect(groups(state)).toEqual([[2], [1, 3]]);
    expect(state.active).toBe(2);
    const single = emptyTabs();
    addTab(single, 1, "Terminal");
    expect(sendActiveTo(single, 0)).toBe(false);
  });
});

describe("reports from tabs not opened (F49)", () => {
  it("find a kept tab by the id its program runs under", () => {
    const kept = {
      tabs: [
        { name: "Claude Code", group: 0 as const, agent: "claude", session: "s1", terminal: "t1" },
        { name: "Old", group: 0 as const, agent: "claude", session: "s2" },
        { name: "Terminal", group: 1 as const, terminal: "t3" },
      ],
      active: 0,
      shown: [0, 2] as [number | null, number | null],
    };
    expect(keptTabByKey(kept, "t1")?.name).toBe("Claude Code");
    // Tabs kept before their own id was kept ran under their session (F43).
    expect(keptTabByKey(kept, "s2")?.name).toBe("Old");
    expect(keptTabByKey(kept, "s1")).toBeUndefined();
    expect(keptTabByKey(kept, "nope")).toBeUndefined();
  });
});

