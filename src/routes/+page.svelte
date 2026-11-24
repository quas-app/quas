<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { homeDir } from "@tauri-apps/api/path";
  import NewWorkspace from "$lib/NewWorkspace.svelte";
  import { mountTerminal, type TerminalHandle } from "$lib/terminal";
  import {
    STATUS_LABELS,
    createWorkspace,
    entryForShortcut,
    entryKey,
    isNewWorkspaceShortcut,
    listEntries,
    listRepos,
    type AgentStatus,
    type Entry,
    type Repo,
  } from "$lib/workspaces";

  let entries = $state<Entry[]>([]);
  let selected = $state("");
  let error = $state<string | null>(null);
  let host: HTMLDivElement;

  // Terminals are created on first selection and kept while their entry exists.
  const terminals = new Map<string, { element: HTMLDivElement; handle: TerminalHandle }>();

  const current = $derived(entries.find((entry) => entry.key === selected));

  // Agent status per entry, from the hooks of the agent in its terminal.
  let statuses = $state<Record<string, AgentStatus>>({});
  // Which entry each running shell belongs to, by backend terminal id.
  const shells = new Map<number, string>();
  let hooksInstalled = $state(true);

  // The new workspace dialog, open when it has its repositories.
  let creating = $state<{ repos: Repo[]; home: string } | null>(null);

  function onShell(key: string, id: number | null) {
    for (const [shell, owner] of shells) if (owner === key) shells.delete(shell);
    if (id === null) delete statuses[key];
    else shells.set(id, key);
  }

  async function select(entry: Entry | undefined) {
    selected = entry?.key ?? "";
    await tick();
    for (const [key, terminal] of terminals) {
      terminal.element.hidden = key !== selected;
    }
    if (!entry) return;
    let terminal = terminals.get(entry.key);
    if (!terminal) {
      const element = document.createElement("div");
      element.className = "pane";
      host.append(element);
      const key = entry.key;
      terminal = { element, handle: mountTerminal(element, entry.cwd, (id) => onShell(key, id)) };
      terminals.set(entry.key, terminal);
    }
    if (!creating) terminal.handle.focus();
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
    if (!keys.has(selected)) await select(entries[0]);
  }

  async function openNewWorkspace() {
    if (creating) return;
    try {
      const [repos, home] = await Promise.all([listRepos(), homeDir()]);
      creating = { repos, home };
    } catch (cause) {
      error = String(cause);
    }
  }

  async function create(name: string, repos: string[], branch: string) {
    // Rejections reach the dialog, which shows them.
    await createWorkspace(name, repos, branch);
    creating = null;
    await refresh();
    await select(entries.find((entry) => entry.key === entryKey(name)));
  }

  function closeNewWorkspace() {
    creating = null;
    if (current) terminals.get(current.key)?.handle.focus();
  }

  function onKeydown(event: KeyboardEvent) {
    if (creating) return;
    if (isNewWorkspaceShortcut(event)) {
      event.preventDefault();
      event.stopPropagation();
      openNewWorkspace();
      return;
    }
    const entry = entryForShortcut(event, entries, selected);
    if (!entry) return;
    event.preventDefault();
    event.stopPropagation();
    select(entry);
  }

  // Clicking anywhere but a control or a terminal keeps keyboard focus where
  // it is, so a stray click never leaves the keyboard without a target.
  function onMousedown(event: MouseEvent) {
    if (!(event.target as Element).closest("button, input, .pane")) event.preventDefault();
  }

  async function onFocus() {
    await refresh();
    if (!creating && current) terminals.get(current.key)?.handle.focus();
  }

  onMount(() => {
    refresh().then(() => select(entries[0]));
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
            {#if index < 9}<kbd>⌘{index + 1}</kbd>{/if}
          </button>
        </li>
      {/each}
    </ul>
    <button class="new" onclick={openNewWorkspace}>New workspace <kbd>⌘N</kbd></button>
    {#if error}<p class="error">{error}</p>{/if}
    {#if !hooksInstalled}
      <p class="hint">Agent status is off. Run <code>quas hook install</code> to turn it on.</p>
    {/if}
  </nav>

  <main>
    {#if current}
      <header>
        <h1>
          {current.name}
          {#if statuses[current.key]}
            <span class="label {statuses[current.key]}">
              {STATUS_LABELS[statuses[current.key] as keyof typeof STATUS_LABELS]}
            </span>
          {/if}
        </h1>
        <p class="repos">
          {#each current.workspace.repos as repo (repo.name)}
            <span>{repo.name} <span class="branch">({repo.branch})</span></span>
          {/each}
        </p>
      </header>
    {:else}
      <div class="empty">
        <p>No workspaces yet.</p>
        <p>Press <kbd>⌘N</kbd> to create one from your repositories.</p>
      </div>
    {/if}
    <div class="terminals" hidden={!current} bind:this={host}></div>
  </main>
</div>

{#if creating}
  <NewWorkspace repos={creating.repos} home={creating.home} onCreate={create} onCancel={closeNewWorkspace} />
{/if}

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

  .new {
    color: #8c8c8c;
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    text-align: center;
    color: #8c8c8c;
    line-height: 1.6;
  }

  .empty p {
    margin: 0;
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
