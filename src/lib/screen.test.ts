import { describe, expect, it } from "vitest";
import { shownAgain, withoutPrompt } from "$lib/screen";

describe("a kept screen shown again (F23-2)", () => {
  it("leaves out the prompt the shell was waiting at, with what follows it", () => {
    const screen = "% npm test\r\n\x1b[32m 43 passed\x1b[0m\r\n% \x1b[?2004h";
    expect(withoutPrompt(screen)).toBe("% npm test\r\n\x1b[32m 43 passed\x1b[0m");
  });

  it("leaves nothing of a screen with only a prompt", () => {
    expect(withoutPrompt("% \x1b[?2004h")).toBe("");
  });

  it("keeps the last line a running program showed", () => {
    expect(shownAgain("% npm run dev\r\nready on :5173", true)).toBe("% npm run dev\r\nready on :5173");
    expect(shownAgain("% ls\r\na b\r\n% ", false)).toBe("% ls\r\na b");
  });

  it("leaves out a full-screen program's screen, and the line that started it while it runs", () => {
    const screen = "% cd x\r\n% testbed \x1b[1B\x1b[43D\x1b[?1049h\x1b[H 1 Repos  [2 Components]\r\n% \x1b[?2004h";
    expect(shownAgain(screen, true)).toBe("% cd x");
    expect(shownAgain(screen, false)).toBe("% cd x\r\n% testbed ");
  });
});
