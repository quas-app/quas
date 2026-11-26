<!--
  Asks before quitting while programs run in terminal tabs (F26).
-->
<script lang="ts">
  import Dialog from "$lib/Dialog.svelte";

  /** A terminal tab whose program stops when Quas quits. */
  export type Running = { workspace: string; tab: string; command: string };

  type Props = {
    running: Running[];
    onQuit: () => Promise<void>;
    onCancel: () => void;
  };

  let { running, onQuit, onCancel }: Props = $props();

  let busy = $state(false);

  async function quit() {
    if (busy) return;
    busy = true;
    await onQuit();
  }
</script>

<Dialog
  label="Quit Quas"
  {busy}
  progress="Keeping what the terminals show…"
  primary="Quit"
  primaryBusy="Quitting…"
  danger
  fields={() => []}
  onPrimary={quit}
  {onCancel}
>
  <div class="field">
    <span class="caption">Quit</span>
    <span class="title">Quit Quas?</span>
  </div>
  <div class="body">
    <p>These stop when Quas quits:</p>
    <ul>
      {#each running as item, index (index)}
        <li>
          <span class="where">{item.workspace} › {item.tab}</span>
          <span class="mono command">{item.command}</span>
        </li>
      {/each}
    </ul>
    <p class="note">They are offered again when their tabs come back. <kbd>⌘Q</kbd> again quits too.</p>
  </div>
</Dialog>

<style>
  .title {
    font-size: 14px;
    font-weight: 600;
  }

  .body {
    padding: 12px 16px;
    line-height: 1.5;
  }

  .body p {
    margin: 0;
  }

  ul {
    list-style: none;
    margin: 10px 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  li {
    display: flex;
    gap: 10px;
    align-items: baseline;
    min-width: 0;
  }

  .where {
    flex-shrink: 0;
  }

  .command {
    font-size: 12px;
    color: #8c8c8c;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    color: #6e6e6e;
  }

  .note kbd {
    color: #b4b4b4;
  }

  kbd {
    font-family: Menlo, monospace;
    font-size: 11px;
  }
</style>
