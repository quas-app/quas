<script lang="ts">
  import { onMount, tick } from "svelte";
  import { mountTerminal, type TerminalHandle } from "$lib/terminal";
  import { HOME, entryForShortcut, listEntries, type Entry } from "$lib/workspaces";

  let entries = $state<Entry[]>([HOME]);
  let selected = $state(HOME.key);
  let error = $state<string | null>(null);
  let host: HTMLDivElement;

  // Terminals are created on first selection and kept while their entry exists.
  const terminals = new Map<string, { element: HTMLDivElement; handle: TerminalHandle }>();

  const current = $derived(entries.find((entry) => entry.key === selected) ?? HOME);

  async function select(entry: Entry) {
    selected = entry.key;
    await tick();
    for (const [key, terminal] of terminals) {
      terminal.element.hidden = key !== entry.key;
    }
    let terminal = terminals.get(entry.key);
    if (!terminal) {
      const element = document.createElement("div");
      element.className = "pane";
      host.append(element);
      terminal = { element, handle: mountTerminal(element, entry.cwd) };
      terminals.set(entry.key, terminal);
    }
    terminal.handle.focus();
  }

  async function refresh() {
    try {
      entries = await listEntries();
      error = null;
    } catch (cause) {
      error = String(cause);
      return;
    }
    const keys = new Set(entries.map((entry) => entry.key));
    for (const [key, terminal] of terminals) {
      if (!keys.has(key)) {
        terminal.handle.dispose();
        terminal.element.remove();
        terminals.delete(key);
      }
    }
    if (!keys.has(selected)) await select(HOME);
  }

  function onKeydown(event: KeyboardEvent) {
    const entry = entryForShortcut(event, entries, selected);
    if (!entry) return;
    event.preventDefault();
    event.stopPropagation();
    select(entry);
  }

  // Clicking anywhere but a control or a terminal keeps keyboard focus where
  // it is, so a stray click never leaves the keyboard without a target.
  function onMousedown(event: MouseEvent) {
    if (!(event.target as Element).closest("button, .pane")) event.preventDefault();
  }

  async function onFocus() {
    await refresh();
    terminals.get(selected)?.handle.focus();
  }

  onMount(() => {
    refresh().then(() => select(current));
    return () => {
      for (const terminal of terminals.values()) terminal.handle.dispose();
    };
  });
</script>

<svelte:window onkeydowncapture={onKeydown} onfocus={onFocus} />

<div class="app" role="presentation" onmousedown={onMousedown}>
  <nav aria-label="Workspaces">
    <div class="brand">Quas</div>
    <ul>
      {#each entries as entry, index (entry.key)}
        <li>
          <button class:selected={entry.key === selected} onclick={() => select(entry)}>
            <span class="name">{entry.name}</span>
            {#if index <= 9}<kbd>⌘{index}</kbd>{/if}
          </button>
        </li>
      {/each}
    </ul>
    {#if error}<p class="error">{error}</p>{/if}
  </nav>

  <main>
    <header>
      <h1>{current.name}</h1>
      {#if current.workspace}
        <p class="repos">
          {#each current.workspace.repos as repo (repo.name)}
            <span>{repo.name} <span class="branch">({repo.branch})</span></span>
          {/each}
        </p>
      {/if}
    </header>
    <div class="terminals" bind:this={host}></div>
  </main>
</div>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    height: 100%;
    background: #111111;
    color: #e6e6e6;
    font-family: -apple-system, BlinkMacSystemFont, "Apple SD Gothic Neo", sans-serif;
    font-size: 13px;
    overflow: hidden;
  }

  .app {
    position: fixed;
    inset: 0;
    display: flex;
  }

  nav {
    flex: 0 0 220px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 14px 8px;
    border-right: 1px solid #222222;
    box-sizing: border-box;
    overflow-y: auto;
  }

  .brand {
    padding: 0 8px;
    font-weight: 600;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  button:hover {
    background: #1a1a1a;
  }

  button.selected {
    background: #222222;
  }

  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  kbd {
    font-family: Menlo, monospace;
    font-size: 11px;
    color: #8c8c8c;
  }

  .error {
    margin: 0;
    padding: 0 8px;
    color: #f08a80;
    font-size: 12px;
  }

  main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  header {
    padding: 14px 20px 12px;
    border-bottom: 1px solid #222222;
  }

  h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
  }

  .repos {
    margin: 6px 0 0;
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    font-family: Menlo, monospace;
    font-size: 12px;
  }

  .branch {
    color: #8c8c8c;
  }

  .terminals {
    flex: 1;
    min-height: 0;
    position: relative;
  }

  .terminals :global(.pane) {
    position: absolute;
    inset: 0;
    padding: 8px 0 0 12px;
  }

  .terminals :global(.pane[hidden]) {
    display: none;
  }
</style>
