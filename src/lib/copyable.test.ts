import { describe, expect, it } from "vitest";
import { copyParts, hintLabel, middleCut, shortUrl } from "$lib/copyable";

const copies = (text: string) => copyParts(text).flatMap((part) => (part.copy === undefined ? [] : [part.copy]));

describe("copyParts", () => {
  it("finds links without the punctuation after them", () => {
    expect(copies("See https://github.com/a/b/pull/12. Or (https://x.io/y)")).toEqual(["https://github.com/a/b/pull/12", "https://x.io/y"]);
    expect(copyParts("at https://x.io now").find((part) => part.url)?.text).toBe("https://x.io");
  });

  it("keeps a link's own parentheses", () => {
    expect(copies("https://en.wikipedia.org/wiki/Rust_(language)")).toEqual(["https://en.wikipedia.org/wiki/Rust_(language)"]);
  });

  it("finds issues, references to other repositories and Jira keys", () => {
    expect(copies("Fixed #812 and acme/quas#3471 for PLAT-204")).toEqual(["#812", "acme/quas#3471", "PLAT-204"]);
  });

  it("does not take a channel or an HTML entity for an issue", () => {
    expect(copies("in #general &#39; a#1")).toEqual([]);
  });

  it("finds git hashes with a letter and a digit only", () => {
    expect(copies("commit f3394b1, not 1234567 or deadbeef")).toEqual(["f3394b1"]);
  });

  it("finds paths, with a line number when given", () => {
    expect(copies("in ~/quas/workspaces and src/lib/aide.ts:42 or /usr/bin/env")).toEqual(["~/quas/workspaces", "src/lib/aide.ts:42", "/usr/bin/env"]);
  });

  it("does not take words with a slash for a path", () => {
    expect(copies("read and/or write, 1/2 of it")).toEqual([]);
  });

  it("copies inline code without its backticks", () => {
    const parts = copyParts("run `npm test` now");
    expect(parts).toEqual([{ text: "run " }, { text: "`npm test`", copy: "npm test", kind: "code" }, { text: " now" }]);
  });

  it("says what each is", () => {
    const kinds = copyParts("https://a.io #1 o/r#2 AB-3 f3394b1 src/a.ts `x`").flatMap((part) => (part.kind ? [part.kind] : []));
    expect(kinds).toEqual(["link", "issue", "issue", "Jira issue", "commit", "path", "code"]);
  });

  it("keeps the text whole", () => {
    const text = "See #12, `x` and https://a.io/b.";
    expect(copyParts(text).map((part) => part.text).join("")).toBe(text);
  });
});

describe("hintLabel", () => {
  it("reads digits and letters by the physical key, leaving Y", () => {
    expect(hintLabel("Digit3")).toBe("3");
    expect(hintLabel("KeyB")).toBe("b");
    expect(hintLabel("KeyY")).toBeNull();
    expect(hintLabel("Escape")).toBeNull();
  });
});

describe("middleCut", () => {
  it("shortens long text by its middle", () => {
    expect(middleCut("short")).toBe("short");
    const cut = middleCut("a".repeat(30) + "b".repeat(30));
    expect(cut).toHaveLength(40);
    expect(cut).toMatch(/^a+…b+$/);
  });
});

describe("shortUrl", () => {
  it("shows a link without its scheme, www, query or fragment, cut at 40", () => {
    expect(shortUrl("https://www.example.com/a?b=1#c")).toBe("example.com/a");
    expect(shortUrl("https://acmeworkspace.slack.com/archives/C0123456789/p1700000000000000?thread_ts=1.2")).toBe("acmeworkspace.slack.com/archives/C012345…");
  });
});
