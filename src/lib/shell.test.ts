import { describe, expect, it } from "vitest";
import { reportedCommand } from "$lib/shell";

/** Base64 of `text` as UTF-8, as `base64` in the hook writes it. */
const encode = (text: string) => btoa(String.fromCharCode(...new TextEncoder().encode(text)));

describe("command lines the shell reports (F24-4)", () => {
  it("decodes the line a command starts with, Korean included", () => {
    expect(reportedCommand(`command;${encode("testbed")}`)).toBe("testbed");
    expect(reportedCommand(`command;${encode("echo 안녕 | tee log")}`)).toBe("echo 안녕 | tee log");
  });

  it("is none once the command has ended, or for anything else", () => {
    expect(reportedCommand("command;")).toBeNull();
    expect(reportedCommand("other;dGVzdA==")).toBeNull();
    expect(reportedCommand("command;not base64!")).toBeNull();
  });
});
