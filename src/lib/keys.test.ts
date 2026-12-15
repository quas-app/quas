import { describe, expect, it } from "vitest";
import { arrowStep, isContextMenuKey, isShiftEnter, xtermTypes, lineScrollStep, linesPerRepeat, moveTabStep, turnsAfterFlip, wheelTurns, wheelWay, pageScrollStep, recentTabStep, tabShortcut } from "$lib/keys";
import {
  entryForShortcut,
  isAddRepositoriesShortcut,
  isNewWorkspaceShortcut,
  isRemoveRepositoriesShortcut,
  isRemoveWorkspaceShortcut,
  type Entry,
} from "$lib/workspaces";

/** A key press: physical `code`, the produced `key`, and modifiers. */
function press(code: string, init: Partial<KeyboardEvent> = {}): KeyboardEvent {
  return {
    code,
    key: "",
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    isComposing: false,
    ...init,
  } as KeyboardEvent;
}

const cmd = { metaKey: true };

describe("tab shortcuts (F7, F15, F16)", () => {
  it("maps ⌘T, ⌘W and the next and previous keys", () => {
    expect(tabShortcut(press("KeyT", cmd))).toBe("new");
    expect(tabShortcut(press("KeyW", cmd))).toBe("close");
    expect(tabShortcut(press("KeyR", { ...cmd, shiftKey: true }))).toBe("rename");
    expect(tabShortcut(press("KeyR", cmd))).toBeNull();
    expect(tabShortcut(press("BracketRight", { ...cmd, shiftKey: true }))).toBe("next");
    expect(tabShortcut(press("BracketLeft", { ...cmd, shiftKey: true }))).toBe("previous");
    // ⌘⌥→ and ⌘⌥← did the same until F7-4 kept only the brackets.
    expect(tabShortcut(press("ArrowRight", { ...cmd, altKey: true }))).toBeNull();
    expect(tabShortcut(press("ArrowLeft", { ...cmd, altKey: true }))).toBeNull();
  });

  it("matches the physical key, whatever the input source produces", () => {
    expect(tabShortcut(press("KeyT", { ...cmd, key: "ㅅ" }))).toBe("new");
  });

  it("ignores ⌘⇧T, keys without ⌘, and ⌃ combinations", () => {
    expect(tabShortcut(press("KeyT", { ...cmd, shiftKey: true }))).toBeNull();
    expect(tabShortcut(press("KeyT"))).toBeNull();
    expect(tabShortcut(press("KeyT", { ...cmd, ctrlKey: true }))).toBeNull();
    expect(tabShortcut(press("ArrowRight", { ...cmd, altKey: true, shiftKey: true }))).toBeNull();
  });

  it("takes ⌃Tab and ⌃⇧Tab for recent tabs only", () => {
    expect(recentTabStep(press("Tab", { ctrlKey: true }))).toBe(1);
    expect(recentTabStep(press("Tab", { ctrlKey: true, shiftKey: true }))).toBe(-1);
    expect(recentTabStep(press("Tab"))).toBe(0);
    expect(recentTabStep(press("Tab", { ctrlKey: true, metaKey: true }))).toBe(0);
  });
});

describe("moving tabs (F17, F45)", () => {
  it("maps ⇧⌘← and ⇧⌘→ to a place left and right", () => {
    expect(moveTabStep(press("ArrowLeft", { ...cmd, shiftKey: true }))).toBe(-1);
    expect(moveTabStep(press("ArrowRight", { ...cmd, shiftKey: true }))).toBe(1);
    expect(moveTabStep(press("ArrowRight", cmd))).toBe(0);
    expect(moveTabStep(press("ArrowRight", { ...cmd, shiftKey: true, altKey: true }))).toBe(0);
  });
});

describe("workspace shortcuts (F3, F5, F6)", () => {
  const entries = ["a", "b", "c"].map((name) => ({ key: `workspace:${name}`, name }) as Entry);

  it("selects by number", () => {
    expect(entryForShortcut(press("Digit2", cmd), entries)?.name).toBe("b");
    expect(entryForShortcut(press("Digit9", cmd), entries)).toBeUndefined();
    expect(entryForShortcut(press("Digit2", { ...cmd, shiftKey: true }), entries)).toBeUndefined();
  });

  it("selects nothing with ⌘↑ ⌘↓ (F3-8)", () => {
    expect(entryForShortcut(press("ArrowDown", { ...cmd, key: "ArrowDown" }), entries)).toBeUndefined();
    expect(entryForShortcut(press("ArrowUp", { ...cmd, key: "ArrowUp" }), entries)).toBeUndefined();
  });

  it("maps the dialog shortcuts", () => {
    expect(isNewWorkspaceShortcut(press("KeyN", cmd))).toBe(true);
    expect(isAddRepositoriesShortcut(press("KeyA", { ...cmd, shiftKey: true }))).toBe(true);
    expect(isRemoveRepositoriesShortcut(press("Backspace", { ...cmd, shiftKey: true }))).toBe(true);
    expect(isRemoveWorkspaceShortcut(press("Backspace", cmd))).toBe(true);
    expect(isRemoveWorkspaceShortcut(press("Backspace", { ...cmd, shiftKey: true }))).toBe(false);
  });
});

describe("list arrows", () => {
  it("steps with ↑ ↓, but not while composing or with ⌘", () => {
    expect(arrowStep(press("ArrowDown", { key: "ArrowDown" }))).toBe(1);
    expect(arrowStep(press("ArrowUp", { key: "ArrowUp" }))).toBe(-1);
    expect(arrowStep(press("ArrowDown", { key: "ArrowDown", isComposing: true }))).toBe(0);
    expect(arrowStep(press("ArrowDown", { key: "ArrowDown", metaKey: true }))).toBe(0);
  });
});

describe("a new line in an agent's input (F34)", () => {
  const key = (init: Partial<KeyboardEvent>) =>
    ({ key: "Enter", shiftKey: false, altKey: false, ctrlKey: false, metaKey: false, isComposing: false, ...init }) as KeyboardEvent;

  it("is ⇧↵ alone, not ↵ or other combinations, nor while composing", () => {
    expect(isShiftEnter(key({ shiftKey: true }))).toBe(true);
    expect(isShiftEnter(key({}))).toBe(false);
    expect(isShiftEnter(key({ shiftKey: true, metaKey: true }))).toBe(false);
    expect(isShiftEnter(key({ shiftKey: true, altKey: true }))).toBe(false);
    expect(isShiftEnter(key({ shiftKey: true, isComposing: true }))).toBe(false);
    expect(isShiftEnter(key({ shiftKey: true, keyCode: 229 }))).toBe(false);
    expect(isShiftEnter(key({ key: "a", shiftKey: true }))).toBe(false);
  });
});

describe("the context menu key (F40-1)", () => {
  it("is ⇧F10 alone", () => {
    expect(isContextMenuKey(press("F10", { shiftKey: true }))).toBe(true);
    expect(isContextMenuKey(press("F10"))).toBe(false);
    expect(isContextMenuKey(press("F10", { shiftKey: true, metaKey: true }))).toBe(false);
    expect(isContextMenuKey(press("F10", { shiftKey: true, ctrlKey: true }))).toBe(false);
    expect(isContextMenuKey(press("F10", { shiftKey: true, altKey: true }))).toBe(false);
  });
});

describe("scrolling a line (F44-1)", () => {
  it("is ⇧↑ up and ⇧↓ down", () => {
    expect(lineScrollStep(press("ArrowUp", { key: "ArrowUp", shiftKey: true }))).toBe(-1);
    expect(lineScrollStep(press("ArrowDown", { key: "ArrowDown", shiftKey: true }))).toBe(1);
  });

  it("is not the arrows alone or with another modifier", () => {
    expect(lineScrollStep(press("ArrowUp", { key: "ArrowUp" }))).toBe(0);
    expect(lineScrollStep(press("ArrowUp", { key: "ArrowUp", shiftKey: true, metaKey: true }))).toBe(0);
    expect(lineScrollStep(press("ArrowDown", { key: "ArrowDown", shiftKey: true, altKey: true }))).toBe(0);
    expect(lineScrollStep(press("ArrowDown", { key: "ArrowDown", shiftKey: true, ctrlKey: true }))).toBe(0);
    expect(lineScrollStep(press("PageUp", { key: "PageUp", shiftKey: true }))).toBe(0);
  });

  it("is the physical key, also as an input method such as Korean reports it", () => {
    expect(lineScrollStep(press("ArrowUp", { key: "Process", keyCode: 229, shiftKey: true }))).toBe(-1);
    expect(lineScrollStep(press("ArrowDown", { key: "Process", keyCode: 229, shiftKey: true, isComposing: true }))).toBe(1);
  });
});

describe("holding ⇧↑ or ⇧↓ (F44-5)", () => {
  it("scrolls one line at first", () => {
    expect(linesPerRepeat(0)).toBe(1);
    expect(linesPerRepeat(199)).toBe(1);
  });

  it("scrolls a line more for every 0.2 seconds held", () => {
    expect(linesPerRepeat(200)).toBe(2);
    expect(linesPerRepeat(450)).toBe(3);
  });

  it("scrolls at most 10 lines per repeat", () => {
    expect(linesPerRepeat(1800)).toBe(10);
    expect(linesPerRepeat(60_000)).toBe(10);
  });
});

describe("scrolling a page (F44-2)", () => {
  it("is PageUp and PageDown, with or without ⇧", () => {
    expect(pageScrollStep(press("PageUp", { key: "PageUp" }))).toBe(-1);
    expect(pageScrollStep(press("PageDown", { key: "PageDown" }))).toBe(1);
    expect(pageScrollStep(press("PageUp", { key: "PageUp", shiftKey: true }))).toBe(-1);
  });

  it("is ⌥⇧↑ and ⌥⇧↓ too, in any input source", () => {
    expect(pageScrollStep(press("ArrowUp", { key: "ArrowUp", altKey: true, shiftKey: true }))).toBe(-1);
    expect(pageScrollStep(press("ArrowDown", { key: "Process", altKey: true, shiftKey: true }))).toBe(1);
    expect(pageScrollStep(press("ArrowUp", { key: "ArrowUp", altKey: true }))).toBe(0);
    expect(pageScrollStep(press("ArrowUp", { key: "ArrowUp", altKey: true, shiftKey: true, metaKey: true }))).toBe(0);
    expect(pageScrollStep(press("ArrowLeft", { key: "ArrowLeft", altKey: true, shiftKey: true }))).toBe(0);
  });

  it("is not with ⌘, ⌥ or ⌃, nor another key", () => {
    expect(pageScrollStep(press("PageUp", { key: "PageUp", metaKey: true }))).toBe(0);
    expect(pageScrollStep(press("PageDown", { key: "PageDown", altKey: true }))).toBe(0);
    expect(pageScrollStep(press("PageDown", { key: "PageDown", ctrlKey: true }))).toBe(0);
    expect(pageScrollStep(press("Home", { key: "Home" }))).toBe(0);
  });
});

describe("keys xterm.js types itself (F1-4)", () => {
  it("are the keys that make text or a control sequence", () => {
    expect(xtermTypes(press("KeyA", { key: "a", keyCode: 65 }))).toBe(true);
    expect(xtermTypes(press("Space", { key: " ", keyCode: 32 }))).toBe(true);
    expect(xtermTypes(press("Enter", { key: "Enter", keyCode: 13 }))).toBe(true);
  });

  it("are not a modifier held alone, as Shift for a doubled consonant", () => {
    for (const [code, key, keyCode] of [
      ["ShiftLeft", "Shift", 16],
      ["ControlLeft", "Control", 17],
      ["AltLeft", "Alt", 18],
      ["MetaLeft", "Meta", 91],
      ["CapsLock", "CapsLock", 20],
    ] as const) {
      expect(xtermTypes(press(code, { key, keyCode, shiftKey: key === "Shift" }))).toBe(false);
    }
  });

  it("are not what the input method takes, nor the input source key", () => {
    expect(xtermTypes(press("KeyR", { key: "ㄲ", keyCode: 229, shiftKey: true }))).toBe(false);
    expect(xtermTypes(press("Unidentified", { key: "Unidentified", keyCode: 0 }))).toBe(false);
  });
});

describe("the wheel for an agent scrolling itself (F44-7)", () => {
  it("is SGR mouse reports over a point, up or down", () => {
    expect(wheelTurns(-2, 40, 12, "SGR")).toBe("\x1b[<64;40;12M\x1b[<64;40;12M");
    expect(wheelTurns(1, 40, 12, "SGR")).toBe("\x1b[<65;40;12M");
  });

  it("is the default encoding's reports when the program asks for no other", () => {
    expect(wheelTurns(1, 1, 1, "DEFAULT")).toBe("\x1b[M" + String.fromCharCode(32 + 65, 33, 33));
  });

  it("adds a turn when the way flips within Claude Code's memory of it", () => {
    // Up after down a second before: one more, for Claude Code to drop.
    expect(turnsAfterFlip(-1, 1, 0, 1000)).toBe(-2);
    expect(turnsAfterFlip(3, -1, 0, 1500)).toBe(4);
    // The same way, a first turn, or long after: as many as asked.
    expect(turnsAfterFlip(-1, -1, 0, 10)).toBe(-1);
    expect(turnsAfterFlip(-1, 0, 0, 10)).toBe(-1);
    expect(turnsAfterFlip(-1, 1, 0, 1501)).toBe(-1);
  });

  it("tells the way of the last wheel report sent, whatever sent it", () => {
    expect(wheelWay("\x1b[<65;40;12M\x1b[<64;40;12M")).toBe(-1);
    // With ⇧ held, from the mouse.
    expect(wheelWay("\x1b[<69;3;4M")).toBe(1);
    // Not a click, a horizontal turn, or typing.
    expect(wheelWay("\x1b[<0;3;4M")).toBe(0);
    expect(wheelWay("\x1b[<66;3;4M")).toBe(0);
    expect(wheelWay("hello")).toBe(0);
  });

  it("is nothing for no turn", () => {
    expect(wheelTurns(0, 1, 1, "SGR")).toBe("");
  });
});

