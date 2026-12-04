/**
 * Tooltips Quas draws itself, in its own look, instead of the system's
 * (F33-9): `use:tip={"Close (⌘W)"}` on any element. One shows after the
 * pointer rests on the element a moment, below it, or above when there is no
 * room, and goes when the pointer leaves, presses, or the page scrolls. Its
 * text may hold line breaks.
 */

/** How long the pointer rests before the tooltip shows, as macOS waits. */
export const TIP_DELAY_MS = 500;

let box: HTMLDivElement | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;
let owner: HTMLElement | null = null;

function element(): HTMLDivElement {
  if (box) return box;
  box = document.createElement("div");
  box.className = "quas-tip";
  box.setAttribute("role", "tooltip");
  Object.assign(box.style, {
    position: "fixed",
    zIndex: "20",
    maxWidth: "320px",
    padding: "4px 8px",
    border: "1px solid var(--line-strong)",
    borderRadius: "5px",
    background: "var(--bg-1)",
    boxShadow: "0 4px 14px rgba(0, 0, 0, 0.5)",
    color: "var(--fg)",
    font: "12px/1.4 -apple-system, BlinkMacSystemFont, sans-serif",
    whiteSpace: "pre-line",
    pointerEvents: "none",
    zoom: "var(--ui-zoom, 1)",
    display: "none",
  } satisfies Partial<CSSStyleDeclaration>);
  document.body.append(box);
  return box;
}

/** Where a tooltip of `size` goes for an element at `rect`, in a `viewport`: below, else above, kept inside. */
export function placeTip(
  rect: { left: number; top: number; bottom: number; width: number },
  size: { width: number; height: number },
  viewport: { width: number; height: number },
): { left: number; top: number } {
  const gap = 6;
  const below = rect.bottom + gap;
  const top = below + size.height <= viewport.height - 4 ? below : Math.max(4, rect.top - gap - size.height);
  const centered = rect.left + rect.width / 2 - size.width / 2;
  const left = Math.min(Math.max(4, centered), Math.max(4, viewport.width - size.width - 4));
  return { left, top };
}

function hide() {
  clearTimeout(timer);
  owner = null;
  if (box) box.style.display = "none";
}

function show(node: HTMLElement, text: string) {
  if (!text || !node.isConnected) return;
  const tip = element();
  tip.textContent = text;
  tip.style.display = "block";
  // Measured in the tooltip's zoom, placed in the viewport's.
  const zoom = Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const size = tip.getBoundingClientRect();
  const { left, top } = placeTip(node.getBoundingClientRect(), size, { width: innerWidth, height: innerHeight });
  tip.style.left = `${left / zoom}px`;
  tip.style.top = `${top / zoom}px`;
  owner = node;
}

/** The action: a tooltip of `text` for `node`; none while `text` is empty. */
export function tip(node: HTMLElement, text: string | null | undefined) {
  let current = text ?? "";
  const enter = () => {
    clearTimeout(timer);
    timer = setTimeout(() => show(node, current), TIP_DELAY_MS);
  };
  node.addEventListener("mouseenter", enter);
  node.addEventListener("mouseleave", hide);
  node.addEventListener("mousedown", hide);
  addEventListener("scroll", hide, true);
  return {
    update(next: string | null | undefined) {
      current = next ?? "";
      if (owner === node) current ? show(node, current) : hide();
    },
    destroy() {
      node.removeEventListener("mouseenter", enter);
      node.removeEventListener("mouseleave", hide);
      node.removeEventListener("mousedown", hide);
      removeEventListener("scroll", hide, true);
      if (owner === node) hide();
    },
  };
}

/**
 * Tooltips for what is put in `root` as HTML, where `use:tip` cannot go:
 * any element in it with `data-tip` shows that text as `tip` does.
 */
export function tipsWithin(root: HTMLElement) {
  let over: HTMLElement | null = null;
  const move = (event: MouseEvent) => {
    const found = (event.target as Element | null)?.closest?.<HTMLElement>("[data-tip]") ?? null;
    const element = found && root.contains(found) ? found : null;
    if (element === over) return;
    over = element;
    clearTimeout(timer);
    if (owner) hide();
    if (element) timer = setTimeout(() => show(element, element.dataset.tip ?? ""), TIP_DELAY_MS);
  };
  const leave = () => {
    over = null;
    clearTimeout(timer);
    hide();
  };
  root.addEventListener("mouseover", move);
  root.addEventListener("mouseleave", leave);
  root.addEventListener("mousedown", leave);
  return {
    destroy() {
      root.removeEventListener("mouseover", move);
      root.removeEventListener("mouseleave", leave);
      root.removeEventListener("mousedown", leave);
      if (over && owner === over) hide();
    },
  };
}
