/**
 * What in an Aide item's text can be copied whole (F55): links, issue and
 * pull request numbers, Jira keys, git hashes, file paths and inline code,
 * found by rule. Plain functions, tested without a page.
 */

/** What a found thing is, as the user calls it. */
export type Kind = "link" | "code" | "issue" | "path" | "Jira issue" | "commit";

/** A piece of text: plain, something to copy, or a link. */
export type Part = { text: string; copy?: string; kind?: Kind; url?: boolean };

// In order of precedence where two could start at the same place.
const FOUND = new RegExp(
  [
    String.raw`(?<url>https?://[^\s<>"'\`]+)`,
    String.raw`\`(?<code>[^\`\n]+)\``,
    String.raw`(?<![\w/.-])(?<ref>[\w.-]+/[\w.-]+#\d+)\b`,
    String.raw`(?<![\w/.~-])(?<path>(?:~|\.{1,2})?/[\w.@-]+(?:/[\w.@-]+)*(?::\d+)?|[\w.@-]+(?:/[\w.@-]+)+\.[A-Za-z]\w*(?::\d+)?)`,
    String.raw`(?<![\w&/#])(?<issue>#\d+)\b`,
    String.raw`\b(?<key>[A-Z][A-Z0-9]+-\d+)\b`,
    String.raw`\b(?<hash>[0-9a-f]{7,40})\b`,
  ].join("|"),
  "g",
);

/** A link ends before punctuation that closes the sentence around it. */
function trimUrl(url: string): string {
  let end = url.length;
  while (end > 0 && ".,;:!?'\"".includes(url[end - 1])) end--;
  // A closing parenthesis only when the link opened one.
  while (end > 0 && url[end - 1] === ")" && (url.slice(0, end).match(/\(/g)?.length ?? 0) < (url.slice(0, end).match(/\)/g)?.length ?? 0)) end--;
  return url.slice(0, end);
}

/** A path is one when it has a folder in it, not a lone `/`. */
function pathLike(path: string): boolean {
  return /[\w@-]/.test(path.replace(/^(~|\.{1,2})?\//, "")) && path !== "/";
}

/** `text` in parts, what can be copied apart from the rest. */
export function copyParts(text: string): Part[] {
  const parts: Part[] = [];
  let at = 0;
  const plain = (end: number) => {
    if (end > at) {
      const last = parts.at(-1);
      if (last && last.copy === undefined) last.text += text.slice(at, end);
      else parts.push({ text: text.slice(at, end) });
    }
  };
  for (const match of text.matchAll(FOUND)) {
    const groups = match.groups ?? {};
    let found = match[0];
    let copy = found;
    let kind: Kind;
    let url = false;
    if (groups.url) {
      found = trimUrl(groups.url);
      copy = found;
      kind = "link";
      url = true;
    } else if (groups.code !== undefined) {
      copy = groups.code.trim();
      if (!copy) continue;
      kind = "code";
    } else if (groups.path) {
      if (!pathLike(groups.path)) continue;
      kind = "path";
    } else if (groups.hash) {
      // A hash has a letter and a digit; a number or a word is not one.
      if (!/\d/.test(groups.hash) || !/[a-f]/.test(groups.hash)) continue;
      kind = "commit";
    } else kind = groups.key ? "Jira issue" : "issue";
    const start = match.index ?? 0;
    if (start < at) continue;
    plain(start);
    parts.push(url ? { text: found, copy, kind, url } : { text: found, copy, kind });
    at = start + found.length;
  }
  plain(text.length);
  return parts;
}

/**
 * A bare link as it shows: without its scheme, `www.`, query or fragment,
 * cut at 40 characters with `…`. Opening and copying keep the whole.
 */
export function shortUrl(url: string): string {
  const shown = url.replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/[?#].*$/, "");
  return shown.length > 40 ? `${shown.slice(0, 40)}…` : shown;
}

/** Shows a bare link `element` short, the whole in its tooltip, when anything was left out. */
function showShort(element: Element, url: string) {
  const short = shortUrl(url);
  element.textContent = short;
  element.classList.add("short-link");
  if (short !== url.replace(/^https?:\/\//, "")) element.setAttribute("data-tip", url);
}

/**
 * Rendered HTML with what can be copied marked as `data-copy`: links by
 * where they go, inline code whole, and what is found in the rest of its
 * text. Code blocks are left as they are.
 */
export function markCopyable(html: string): string {
  const template = document.createElement("template");
  template.innerHTML = html;
  const root = template.content;
  for (const link of root.querySelectorAll("a[href]")) {
    const href = link.getAttribute("href") ?? "";
    if (/^https?:/.test(href)) {
      link.setAttribute("data-copy", href);
      link.setAttribute("data-kind", "link");
      link.setAttribute("data-url", "");
      // A link whose text is its address shows short (F55-4).
      if ((link.textContent ?? "").trim() === href) showShort(link, href);
    }
  }
  for (const code of root.querySelectorAll("code")) {
    if (code.closest("pre, a")) continue;
    const text = code.textContent?.trim();
    if (!text) continue;
    code.setAttribute("data-copy", text);
    code.setAttribute("data-kind", "code");
  }
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const texts: Text[] = [];
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!(node.parentElement?.closest("a, code, pre") ?? null)) texts.push(node as Text);
  }
  for (const node of texts) {
    const parts = copyParts(node.data);
    if (!parts.some((part) => part.copy !== undefined)) continue;
    const pieces = parts.map((part) => {
      if (part.copy === undefined) return document.createTextNode(part.text);
      const element = document.createElement(part.url ? "a" : "span");
      if (part.url) showShort(element, part.copy);
      else element.textContent = part.text;
      element.setAttribute("data-copy", part.copy);
      element.setAttribute("data-kind", part.kind ?? "");
      if (part.url) {
        element.setAttribute("href", part.copy);
        element.setAttribute("data-url", "");
      } else element.className = "copyable";
      return element;
    });
    node.replaceWith(...pieces);
  }
  return template.innerHTML;
}

/** The labels hints take, in order: digits, then letters, Y left for leaving. */
export const HINT_LABELS = [..."1234567890abcdefghijklmnopqrstuvwxz"];

/** The label a key's physical code types, if it is one. */
export function hintLabel(code: string): string | null {
  const digit = /^Digit(\d)$/.exec(code);
  if (digit) return digit[1];
  const letter = /^Key([A-Z])$/.exec(code);
  return letter && letter[1] !== "Y" ? letter[1].toLowerCase() : null;
}

/** `text` shortened to `max` characters by its middle. */
export function middleCut(text: string, max = 40): string {
  if (text.length <= max) return text;
  const head = Math.ceil((max - 1) / 2);
  return `${text.slice(0, head)}…${text.slice(text.length - (max - 1 - head))}`;
}
