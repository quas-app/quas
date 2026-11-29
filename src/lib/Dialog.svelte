<!--
  The frame every Quas dialog shares: a modal box with a close button, a
  footer with key hints, progress and actions, and the keys that drive it.
  `esc` cancels, `⌘↵` runs the primary action, and Tab cycles through
  `fields` without leaving the dialog. While `busy`, nothing can be edited.
-->
<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { tip } from "$lib/tooltip";

  type Props = {
    label: string;
    busy: boolean;
    /** Shown with a spinner while busy. */
    progress: string;
    primary: string;
    /** The primary button's text while busy. */
    primaryBusy: string;
    /** Keeps the primary action from running, while a known problem would only make it fail. */
    blocked?: boolean;
    /** Marks a destructive primary action. */
    danger?: boolean;
    /** Inputs Tab cycles through, in order. */
    fields: () => (HTMLElement | undefined)[];
    onPrimary: () => void;
    onCancel: () => void;
    /** Runs first for every key; returns true when it handled the key. */
    onKey?: (event: KeyboardEvent) => boolean;
    children: Snippet;
    hints?: Snippet;
  };

  let {
    label,
    busy,
    progress,
    primary,
    primaryBusy,
    blocked = false,
    danger = false,
    fields,
    onPrimary,
    onCancel,
    onKey,
    children,
    hints,
  }: Props = $props();

  let dialog: HTMLDivElement;

  function cancel() {
    if (!busy) onCancel();
  }

  // Take focus so the keys work even when the content has no input to focus.
  // A content component focusing its own input after this keeps that focus.
  onMount(() => {
    if (!dialog.contains(document.activeElement)) dialog.focus();
  });

  function onKeydown(event: KeyboardEvent) {
    if (busy) {
      // Nothing to edit while working; keep keys from reaching the page.
      event.preventDefault();
      return;
    }
    if (onKey?.(event)) return;
    if (event.key === "Tab") {
      event.preventDefault();
      const inputs = fields().filter((field): field is HTMLElement => field !== undefined);
      if (inputs.length === 0) return;
      const at = inputs.indexOf(document.activeElement as HTMLElement);
      const next = at < 0 ? 0 : (at + (event.shiftKey ? inputs.length - 1 : 1)) % inputs.length;
      inputs[next].focus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (event.key === "Enter" && event.metaKey) {
      event.preventDefault();
      if (!blocked) onPrimary();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation">
  <div
    class="dialog"
    bind:this={dialog}
    role="dialog"
    aria-modal="true"
    aria-label={label}
    aria-busy={busy}
    tabindex="-1"
    onkeydown={onKeydown}
  >
    <button class="close" tabindex="-1" onclick={cancel} disabled={busy} aria-label="Close" use:tip={"Close"}>×</button>
    {@render children()}
    <div class="footer">
      {#if busy}
        <span class="progress" role="status">
          <span class="spinner" aria-hidden="true"></span>
          {progress}
        </span>
      {:else if hints}
        <span class="keys">{@render hints()}</span>
      {/if}
      <span class="actions">
        <button class="secondary" tabindex="-1" onclick={cancel} disabled={busy}>Cancel</button>
        <button class="primary" class:danger tabindex="-1" onclick={onPrimary} disabled={busy || blocked}>
          {busy ? primaryBusy : primary} <kbd>⌘↵</kbd>
        </button>
      </span>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 12vh;
    background: rgba(0, 0, 0, 0.5);
    z-index: 10;
  }

  .dialog {
    position: relative;
    /* Zoomed with the UI (F32); the window's size is divided by the zoom so
       the dialog still fits it. */
    zoom: var(--ui-zoom, 1);
    width: min(560px, calc((100vw - 32px) / var(--ui-zoom, 1)));
    /* Fit the window; lists inside shrink and scroll first. */
    max-height: calc((88vh - 16px) / var(--ui-zoom, 1));
    display: flex;
    flex-direction: column;
    border: 1px solid #2a2a2a;
    border-radius: 10px;
    background: #161616;
    overflow: hidden;
    outline: none;
  }

  /* Shared building blocks for the dialogs' content. */

  .dialog > :global(*) {
    flex-shrink: 0;
  }

  .dialog :global(.field) {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px 16px;
    border-bottom: 1px solid #222222;
  }

  .dialog :global(label),
  .dialog :global(.caption) {
    font-size: 12px;
    color: #8c8c8c;
  }

  .dialog :global(input) {
    padding: 0;
    border: 0;
    background: transparent;
    color: #e6e6e6;
    font: inherit;
    font-size: 14px;
    outline: none;
  }

  .dialog :global(input::placeholder) {
    color: #5c5c5c;
  }

  .dialog :global(.mono) {
    font-family: Menlo, monospace;
    font-size: 13px;
  }

  .dialog :global(.error) {
    margin: 2px 0 0;
    color: #f08a80;
    font-size: 12px;
  }

  .dialog :global(.note) {
    margin: 2px 0 0;
    color: #6e6e6e;
    font-size: 12px;
  }

  .dialog :global(.error.other) {
    margin: 0;
    padding: 8px 16px;
  }

  .dialog :global(kbd) {
    font-family: Menlo, monospace;
    font-size: 11px;
    color: #8c8c8c;
  }

  .footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
    padding: 10px 12px 10px 16px;
    border-top: 1px solid #222222;
    font-size: 12px;
    color: #6e6e6e;
  }

  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    /* Key hints read as everywhere else in the window (F33-5). */
    font-size: 11px;
  }

  .keys :global(kbd) {
    color: #b4b4b4;
  }

  .progress {
    display: flex;
    align-items: center;
    gap: 8px;
    color: #8c8c8c;
  }

  .spinner {
    width: 12px;
    height: 12px;
    border: 2px solid #3a3a3a;
    border-top-color: #8ab4f8;
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .actions {
    margin-left: auto;
    display: flex;
    gap: 8px;
  }

  .actions button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border-radius: 6px;
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  .secondary {
    border: 1px solid #2e2e2e;
    background: transparent;
    color: #e6e6e6;
  }

  .primary {
    border: 1px solid #8ab4f8;
    background: #8ab4f8;
    color: #0f1a2a;
    font-weight: 600;
  }

  .primary.danger {
    border-color: #f08a80;
    background: #f08a80;
    color: #2a0f0c;
  }

  /* A button's key takes the button's own color (F33-6). */
  .actions button kbd {
    color: inherit;
  }

  .actions button:disabled,
  .close:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .close {
    position: absolute;
    top: 8px;
    right: 10px;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    color: #8c8c8c;
    font-size: 16px;
    line-height: 1;
    cursor: pointer;
  }

  .close:hover:not(:disabled) {
    background: #222222;
    color: #e6e6e6;
  }
</style>
