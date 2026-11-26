import { describe, expect, it } from "vitest";
import { droppedText, escapedPath } from "$lib/drop";

describe("dropping files on a terminal (F30-1)", () => {
  it("escapes what a shell would read, as macOS Terminal does", () => {
    expect(escapedPath("/Users/me/Desktop/Screen Shot 2026-11-26 at 7.49.06 AM.png")).toBe(
      "/Users/me/Desktop/Screen\\ Shot\\ 2026-11-26\\ at\\ 7.49.06\\ AM.png",
    );
    expect(escapedPath("/tmp/it's (1) & $HOME.txt")).toBe("/tmp/it\\'s\\ \\(1\\)\\ \\&\\ \\$HOME.txt");
    expect(escapedPath("/Users/me/스크린샷.png")).toBe("/Users/me/스크린샷.png");
  });

  it("types several paths separated by spaces, with one after, and nothing for none", () => {
    expect(droppedText(["/a/b c", "/d"])).toBe("/a/b\\ c /d ");
    expect(droppedText([])).toBe("");
  });
});
