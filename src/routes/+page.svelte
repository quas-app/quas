<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { homeDir } from "@tauri-apps/api/path";
  import AddRepositories from "$lib/AddRepositories.svelte";
  import NewWorkspace from "$lib/NewWorkspace.svelte";
  import RemoveRepositories from "$lib/RemoveRepositories.svelte";
  import RemoveWorkspace from "$lib/RemoveWorkspace.svelte";
  import { mountTerminal, type TerminalHandle } from "$lib/terminal";
  import {
    STATUS_LABELS,
    addRepositories,
    createWorkspace,
    entryForShortcut,
    entryKey,
    isAddRepositoriesShortcut,
    isNewWorkspaceShortcut,
    isRemoveRepositoriesShortcut,
    isRemoveWorkspaceShortcut,
    listEntries,
    listRepos,
    removeRepositories,
    removeWorkspace,
    uncommittedRepos,
    type AgentStatus,
    type Entry,
    type Repo,
    type Workspace,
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

  // The open dialog, if any, with what it needs to show.
  type OpenDialog =
    | { kind: "new"; repos: Repo[]; home: string }
    | { kind: "add"; workspace: Workspace; repos: Repo[]; home: string }
    | { kind: "remove-repos"; workspace: Workspace; uncommitted: string[] }
    | { kind: "remove"; workspace: Workspace; uncommitted: string[] };
  let dialog = $state<OpenDialog | null>(null);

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
    if (!dialog) terminal.handle.focus();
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

  /** Opens a dialog once what it needs has loaded. */
  async function open(load: () => Promise<OpenDialog>) {
    if (dialog) return;
    try {
      dialog = await load();
    } catch (cause) {
      error = String(cause && typeof cause === "object" && "message" in cause ? cause.message : cause);
    }
  }

  function openNewWorkspace() {
    open(async () => {
      const [repos, home] = await Promise.all([listRepos(), homeDir()]);
      return { kind: "new", repos, home };
    });
  }

  function openAddRepositories() {
    const workspace = current?.workspace;
    if (!workspace) return;
    open(async () => {
      const [repos, home] = await Promise.all([listRepos(), homeDir()]);
      return { kind: "add", workspace, repos, home };
    });
  }

  function openRemoveRepositories() {
    const workspace = current?.workspace;
    if (!workspace) return;
    open(async () => ({ kind: "remove-repos", workspace, uncommitted: await uncommittedRepos(workspace.name) }));
  }

  function openRemoveWorkspace() {
    const workspace = current?.workspace;
    if (!workspace) return;
    open(async () => ({ kind: "remove", workspace, uncommitted: await uncommittedRepos(workspace.name) }));
  }

  // Each action rejects with the reason, which its dialog shows.
  async function create(name: string, repos: string[], branch: string) {
    await createWorkspace(name, repos, branch);
    dialog = null;
    await refresh();
    await select(entries.find((entry) => entry.key === entryKey(name)));
  }

  async function add(workspace: Workspace, repos: string[], branch: string) {
    await addRepositories(workspace.name, repos, branch);
    closeDialog();
    await refresh();
  }

  async function removeRepos(workspace: Workspace, repos: string[], force: boolean) {
    await removeRepositories(workspace.name, repos, force);
    closeDialog();
    await refresh();
  }

  async function remove(workspace: Workspace, force: boolean) {
    await removeWorkspace(workspace.name, force);
    dialog = null;
    // Refreshing closes the removed workspace's terminal and selects another.
    await refresh();
    if (current) terminals.get(current.key)?.handle.focus();
  }

  function closeDialog() {
    dialog = null;
    if (current) terminals.get(current.key)?.handle.focus();
  }

  function onKeydown(event: KeyboardEvent) {
    if (dialog) return;
    const action = isNewWorkspaceShortcut(event)
      ? openNewWorkspace
      : isAddRepositoriesShortcut(event)
        ? openAddRepositories
        : isRemoveRepositoriesShortcut(event)
          ? openRemoveRepositories
          : isRemoveWorkspaceShortcut(event)
            ? openRemoveWorkspace
            : null;
    if (action) {
      event.preventDefault();
      event.stopPropagation();
      action();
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
    if (!dialog && current) terminals.get(current.key)?.handle.focus();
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
        <div class="summary">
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
        </div>
        <div class="tools">
          <button onclick={openAddRepositories}>Add repositories <kbd>⌘⇧A</kbd></button>
          <button onclick={openRemoveRepositories}>Remove repositories <kbd>⌘⇧⌫</kbd></button>
          <button onclick={openRemoveWorkspace}>Remove workspace <kbd>⌘⌫</kbd></button>
        </div>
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

{#if dialog?.kind === "new"}
  <NewWorkspace repos={dialog.repos} home={dialog.home} onCreate={create} onCancel={closeDialog} />
{:else if dialog?.kind === "add"}
  {@const workspace = dialog.workspace}
  <AddRepositories
    {workspace}
    repos={dialog.repos}
    home={dialog.home}
    onAdd={(repos, branch) => add(workspace, repos, branch)}
    onCancel={closeDialog}
  />
{:else if dialog?.kind === "remove-repos"}
  {@const workspace = dialog.workspace}
  <RemoveRepositories
    {workspace}
    uncommitted={dialog.uncommitted}
    onRemove={(repos, force) => removeRepos(workspace, repos, force)}
    onCancel={closeDialog}
  />
{:else if dialog?.kind === "remove"}
  {@const workspace = dialog.workspace}
  <RemoveWorkspace
    {workspace}
    uncommitted={dialog.uncommitted}
    onRemove={(force) => remove(workspace, force)}
    onCancel={closeDialog}
  />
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
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 14px 12px 12px 20px;
    border-bottom: 1px solid #222222;
  }

  .summary {
    flex: 1;
    min-width: 0;
  }

  .tools {
    display: flex;
    gap: 4px;
    margin-top: -4px;
  }

  .tools button {
    width: auto;
    gap: 6px;
    padding: 4px 8px;
    color: #8c8c8c;
    font-size: 12px;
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
