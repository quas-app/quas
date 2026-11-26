import { describe, expect, it } from "vitest";
import { withoutPrompt } from "$lib/screen";

describe("a kept screen shown again (F23-2)", () => {
  it("leaves out the prompt the shell was waiting at, with what follows it", () => {
    const screen = "% npm test\r\n\x1b[32m 43 passed\x1b[0m\r\n% \x1b[?2004h";
    expect(withoutPrompt(screen)).toBe("% npm test\r\n\x1b[32m 43 passed\x1b[0m");
  });

  it("leaves nothing of a screen with only a prompt", () => {
    expect(withoutPrompt("% \x1b[?2004h")).toBe("");
  });
});
