/**
 * Markdown, as agents write their answers, turned into HTML for a
 * notification's popup (F47-12). What the agent wrote is not trusted: the
 * HTML is sanitized, so markup or scripts in it do nothing.
 */
import DOMPurify from "dompurify";
import { marked } from "marked";

export function renderMarkdown(text: string): string {
  const html = marked.parse(text, { async: false, gfm: true, breaks: true });
  return DOMPurify.sanitize(html);
}
