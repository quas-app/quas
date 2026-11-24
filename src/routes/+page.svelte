<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { mountTerminal, type TerminalHandle } from "$lib/terminal";
  import {
    HOME,
    STATUS_LABELS,
    entryForShortcut,
    listEntries,
    type AgentStatus,
    type Entry,
  } from "$lib/workspaces";

  let entries = $state<Entry[]>([HOME]);
  let selected = $state(HOME.key);
  let error = $state<string | null>(null);
  let host: HTMLDivElement;

  // Terminals are created on first selection and kept while their entry exists.
  const terminals = new Map<string, { element: HTMLDivElement; handle: TerminalHandle }>();

  const current = $derived(entries.find((entry) => entry.key === selected) ?? HOME);

  // Agent status per entry, from the hooks of the agent in its terminal.
  let statuses = $state<Record<string, AgentStatus>>({});
  // Which entry each running shell belongs to, by backend terminal id.
  const shells = new Map<number, string>();
  let hooksInstalled = $state(true);

  function onShell(key: string, id: number | null) {
    for (const [shell, owner] of shells) if (owner === key) shells.delete(shell);
    if (id === null) delete statuses[key];
    else shells.set(id, key);
  }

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
      const key = entry.key;
      terminal = { element, handle: mountTerminal(element, entry.cwd, (id) => onShell(key, id)) };
      terminals.set(entry.key, terminal);
    }
    terminal.handle.focus();
  }

  async function refresh() {
    try {
      hooksInstalled = await invoke<boolean>("agent_hooks_installed");
    } catch {
      hooksInstalled = false;
    }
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
        onShell(key, null);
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
    const stopListening = listen<{ terminal: number; status: AgentStatus }>("agent-status", ({ payload }) => {
      const key = shells.get(payload.terminal);
      if (!key) return;
      if (payload.status === "none") delete statuses[key];
      else statuses[key] = payload.status;
    });
    return () => {
      stopListening.then((stop) => stop());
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
            <span class="status {statuses[entry.key] ?? 'none'}" aria-hidden="true"></span>
            <span class="name">{entry.name}</span>
            {#if statuses[entry.key]}
              <span class="visually-hidden">{STATUS_LABELS[statuses[entry.key] as keyof typeof STATUS_LABELS]}</span>
            {/if}
            {#if index <= 9}<kbd>⌘{index}</kbd>{/if}
          </button>
        </li>
      {/each}
    </ul>
    {#if error}<p class="error">{error}</p>{/if}
    {#if !hooksInstalled}
      <p class="hint">Agent status is off. Run <code>quas hook install</code> to turn it on.</p>
    {/if}
  </nav>

  <main>
    <header>
      <h1>
        {current.name}
        {#if statuses[current.key]}
          <span class="label {statuses[current.key]}">
            {STATUS_LABELS[statuses[current.key] as keyof typeof STATUS_LABELS]}
          </span>
        {/if}
      </h1>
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

  .status {
    flex: 0 0 6px;
    height: 6px;
    border-radius: 50%;
  }

  .status.working {
    background: #8ab4f8;
  }

  .status.needs-input {
    background: #e3b341;
  }

  .status.done {
    border: 1px solid #8c8c8c;
    box-sizing: border-box;
  }

  .label {
    margin-left: 8px;
    font-size: 12px;
    font-weight: 400;
    color: #8c8c8c;
  }

  .label.working {
    color: #8ab4f8;
  }

  .label.needs-input {
    color: #e3b341;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .hint {
    margin: auto 0 0;
    padding: 0 8px;
    color: #8c8c8c;
    font-size: 12px;
    line-height: 1.5;
  }

  .hint code {
    font-family: Menlo, monospace;
    color: #e6e6e6;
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
