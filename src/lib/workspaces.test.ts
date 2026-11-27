import { describe, expect, it } from "vitest";
import { describeStatus, type RepoStatus } from "$lib/workspaces";

const clean: RepoStatus = { staged: 0, modified: 0, deleted: 0, untracked: 0, upstream: "origin/main", ahead: 0, behind: 0 };

describe("a worktree's state in words (F38-1)", () => {
  it("says a clean worktree level with its upstream is so", () => {
    expect(describeStatus(clean)).toBe("clean, level with origin/main");
  });

  it("lists changed files and commits ahead and behind", () => {
    const status = { ...clean, staged: 1, modified: 2, untracked: 3, ahead: 4, behind: 5 };
    expect(describeStatus(status)).toBe("1 staged, 2 modified, 3 untracked, 4 ahead of origin/main, 5 behind origin/main");
  });

  it("says a branch without upstream is not pushed yet", () => {
    expect(describeStatus({ ...clean, upstream: null, deleted: 1 })).toBe("1 deleted, not pushed yet");
  });
});
