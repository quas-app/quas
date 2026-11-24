import { describe, expect, it } from "vitest";
import { commonParent, parentPath, splitPath, splitStart, tildePath } from "$lib/paths";

describe("browsing paths (F10)", () => {
  it("splits a path into the directory to list and the typed text", () => {
    expect(splitPath("~/repos/ac")).toEqual({ dir: "~/repos/", partial: "ac" });
    expect(splitPath("~/repos/")).toEqual({ dir: "~/repos/", partial: "" });
    expect(splitPath("~")).toBeNull();
  });

  it("goes up one directory from a path ending in /", () => {
    expect(parentPath("~/repos/acme/")).toBe("~/repos/");
    expect(parentPath("/tmp/")).toBe("/");
    expect(parentPath("~/")).toBeNull();
    expect(parentPath("~/repos/ac")).toBeNull();
  });

  it("writes the home directory as ~, only at a path boundary", () => {
    expect(tildePath("/Users/me/repos", "/Users/me")).toBe("~/repos");
    expect(tildePath("/Users/me", "/Users/me/")).toBe("~");
    expect(tildePath("/Users/meow/repos", "/Users/me")).toBe("/Users/meow/repos");
  });

  it("starts adding repositories at their deepest common directory", () => {
    expect(commonParent(["/Users/me/repos/acme/api", "/Users/me/repos/acme/web"], "/Users/me")).toBe("~/repos/acme/");
    expect(commonParent(["/Users/me/repos/acme/api", "/Users/me/work/x"], "/Users/me")).toBe("~/");
    expect(commonParent([], "/Users/me")).toBe("~/");
  });
});

describe("choosing where a branch starts (F12)", () => {
  it("finds a repository's branches after an @", () => {
    expect(splitStart("~/repos/matrix@release/2")).toEqual({ dir: "~/repos/", name: "matrix", partial: "release/2" });
    expect(splitStart("~/repos/matrix@")).toEqual({ dir: "~/repos/", name: "matrix", partial: "" });
    expect(splitStart("~/repos/matrix")).toBeNull();
    expect(splitStart("~/repos/@x")).toBeNull();
  });
});
