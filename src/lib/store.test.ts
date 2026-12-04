import { beforeEach, describe, expect, it, vi } from "vitest";

const files: { contents: string | null; writes: string[] } = { contents: null, writes: [] };

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (command: string, args?: { contents: string }) => {
    if (command === "store_read") return files.contents;
    if (command === "store_write") {
      files.writes.push(args!.contents);
      files.contents = args!.contents;
    }
  }),
}));

const { loadStore, store, storeWritten } = await import("./store");

function storage(values: Record<string, string>): Storage {
  const keys = Object.keys(values);
  return {
    length: keys.length,
    key: (index: number) => keys[index] ?? null,
    getItem: (key: string) => values[key] ?? null,
    setItem: () => {},
    removeItem: () => {},
    clear: () => {},
  };
}

describe("store", () => {
  beforeEach(() => {
    files.contents = null;
    files.writes = [];
  });

  it("reads what the file keeps", async () => {
    files.contents = JSON.stringify({ "quas.sidebarWidth": "240" });
    await loadStore(storage({ "quas.sidebarWidth": "300" }));
    expect(store.getItem("quas.sidebarWidth")).toBe("240");
    expect(files.writes).toEqual([]);
  });

  it("moves Quas's own keys from the webview's storage once, before there is a file", async () => {
    await loadStore(storage({ "quas.tabs:/w/a": "[]", other: "x" }));
    await storeWritten();
    expect(store.getItem("quas.tabs:/w/a")).toBe("[]");
    expect(store.getItem("other")).toBeNull();
    expect(JSON.parse(files.contents!)).toEqual({ "quas.tabs:/w/a": "[]" });
  });

  it("writes every change, the latest last, and nothing for no change", async () => {
    files.contents = "{}";
    await loadStore(storage({}));
    store.setItem("quas.a", "1");
    store.setItem("quas.a", "2");
    store.setItem("quas.b", "3");
    store.removeItem("quas.b");
    await storeWritten();
    expect(JSON.parse(files.contents!)).toEqual({ "quas.a": "2" });
    const count = files.writes.length;
    store.setItem("quas.a", "2");
    store.removeItem("quas.missing");
    await storeWritten();
    expect(files.writes.length).toBe(count);
    expect(store.length).toBe(1);
    expect(store.key(0)).toBe("quas.a");
  });
});
