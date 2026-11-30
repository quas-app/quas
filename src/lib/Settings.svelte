<!--
  Settings (F52): what cannot be set where it is used, over the whole
  window. It closes nothing under it and, closed, lifts away to show what
  was there, Aide included, as it was. Its first section is Aide, where
  sources such as Slack will be connected.
-->
<script lang="ts">
  type Props = { onClose: () => void };
  let { onClose }: Props = $props();
</script>

<div class="settings" role="dialog" aria-modal="true" aria-label="Settings">
  <!-- The same row as the workspace's header, with the sidebar hidden: the button, then the title (F14-2). -->
  <header class="settings-head">
    <button class="tool close" onclick={onClose}>Close <kbd>esc</kbd></button>
    <h1>Settings</h1>
  </header>
  <div class="settings-body">
    <section class="settings-section" aria-labelledby="settings-aide">
      <h2 id="settings-aide">Aide</h2>
      <p class="about">Sources that add to what Aide shows, besides agents' reports.</p>
      <p class="label">Sources</p>
      <p class="empty">No sources to connect yet.</p>
    </section>
  </div>
</div>

<style>
  /* Over everything, sidebar included, and opaque: nothing under it shows
     or takes a key while it is open. */
  .settings {
    position: fixed;
    inset: 0;
    z-index: 15;
    display: flex;
    flex-direction: column;
    background: var(--bg-0);
    -webkit-user-select: none;
    user-select: none;
  }

  /* As the workspace's header: its padding, line and title. */
  .settings-head {
    zoom: var(--ui-zoom, 1);
    display: flex;
    align-items: flex-start;
    gap: 0 12px;
    padding: 14px 12px 12px 20px;
    border-bottom: 1px solid var(--line);
  }

  h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--fg-strong);
  }

  /* One column from the title's left edge, as the app's lists are; not
     centered, which would read as a dialog. */
  .settings-body {
    zoom: var(--ui-zoom, 1);
    max-width: 640px;
    padding: 20px;
  }

  h2 {
    margin: 0 0 4px;
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-strong);
  }

  .about {
    margin: 0;
    font-size: 12px;
    color: var(--fg-mid);
  }

  /* As Aide's section labels. */
  .label {
    margin: 16px 0 0;
    height: 24px;
    line-height: 24px;
    font-size: 11px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-dim);
  }

  .empty {
    margin: 0;
    font-size: 12px;
    color: var(--fg-dim);
  }

  /* The tool buttons' one look (F33-8), as in the main page. */
  .tool {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    padding: 4px 8px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--fg-mid);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  /* Its text starts at the header's padding, as Show sidebar's does. */
  .tool.close {
    margin: -4px 0 0 -8px;
  }

  .tool:hover {
    background: var(--bg-2);
  }

  .tool:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .tool kbd {
    font-family: Menlo, monospace;
    font-size: 11px;
    color: var(--fg);
  }
</style>
