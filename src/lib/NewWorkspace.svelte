<script lang="ts">
  import { onMount } from "svelte";
  import { fuzzyMatch } from "$lib/fuzzy";
  import type { Repo } from "$lib/workspaces";

  type Props = {
    repos: Repo[];
    /** Shown as ~ in repository paths. */
    home: string;
    onCreate: (name: string, repos: string[], branch: string) => Promise<void>;
    onCancel: () => void;
  };

  let { repos, home, onCreate, onCancel }: Props = $props();

  let name = $state("");
  let branch = $state("");
  let query = $state("");
  let chosen = $state<Repo[]>([]);
  let highlighted = $state(0);
  let error = $state<string | null>(null);
  let busy = $state(false);
  let nameInput: HTMLInputElement;

  const candidates = $derived.by(() => {
    const open = repos.filter((repo) => !chosen.some((picked) => picked.path === repo.path));
    if (!query) return open.map((repo) => ({ repo, positions: [] as number[] }));
    return open
      .map((repo) => ({ repo, match: fuzzyMatch(query, repo.name) }))
      .filter((item) => item.match !== null)
      .sort((a, b) => b.match!.score - a.match!.score)
      .map((item) => ({ repo: item.repo, positions: item.match!.positions }));
  });

  $effect(() => {
    // Keep the highlight on the list as it changes.
    if (highlighted >= candidates.length) highlighted = Math.max(candidates.length - 1, 0);
  });

  function shortPath(path: string): string {
    return home && path.startsWith(home) ? "~" + path.slice(home.length) : path;
  }

  function pick(repo: Repo) {
    chosen = [...chosen, repo];
    query = "";
    highlighted = 0;
  }

  function unpick(repo: Repo) {
    chosen = chosen.filter((picked) => picked.path !== repo.path);
  }

  async function create() {
    if (busy) return;
    if (!name) return void (error = "Enter a name.");
    if (chosen.length === 0) return void (error = "Choose at least one repository.");
    busy = true;
    error = null;
    try {
      await onCreate(name, chosen.map((repo) => repo.path), branch);
    } catch (cause) {
      error = String(cause);
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
    } else if (event.key === "Enter" && event.metaKey) {
      event.preventDefault();
      create();
    }
  }

  function onSearchKeydown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      highlighted = Math.min(highlighted + 1, candidates.length - 1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      highlighted = Math.max(highlighted - 1, 0);
    } else if (event.key === "Enter" && !event.metaKey && !event.isComposing) {
      event.preventDefault();
      const item = candidates[highlighted];
      if (item) pick(item.repo);
    } else if (event.key === "Backspace" && query === "" && chosen.length > 0) {
      event.preventDefault();
      chosen = chosen.slice(0, -1);
    }
  }

  onMount(() => nameInput.focus());
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation">
  <div class="dialog" role="dialog" aria-modal="true" aria-label="New workspace" tabindex="-1" onkeydown={onKeydown}>
    <div class="field">
      <label for="workspace-name">New workspace</label>
      <input
        id="workspace-name"
        bind:this={nameInput}
        bind:value={name}
        placeholder="name, e.g. webhook-retry"
        autocomplete="off"
        spellcheck="false"
      />
    </div>
    <div class="field">
      <label for="workspace-branch">Branch</label>
      <input
        id="workspace-branch"
        class="mono"
        bind:value={branch}
        placeholder={name || "same as the name"}
        autocomplete="off"
        spellcheck="false"
      />
    </div>
    <div class="field">
      <label for="workspace-repos">Repositories</label>
      <div class="picker">
        {#each chosen as repo (repo.path)}
          <button class="chip" onclick={() => unpick(repo)} title="Remove {repo.name}">{repo.name} ×</button>
        {/each}
        <input
          id="workspace-repos"
          bind:value={query}
          onkeydown={onSearchKeydown}
          placeholder={chosen.length ? "" : "type to search"}
          autocomplete="off"
          spellcheck="false"
        />
      </div>
    </div>
    <ul class="results" aria-label="Matching repositories">
      {#each candidates as item, index (item.repo.path)}
        <li>
          <button class:highlighted={index === highlighted} onclick={() => pick(item.repo)}>
            <span class="repo-name">
              {#each item.repo.name.split("") as char, at}<span class:hit={item.positions.includes(at)}>{char}</span>{/each}
            </span>
            <span class="repo-path">{shortPath(item.repo.path)}</span>
          </button>
        </li>
      {:else}
        <li class="empty">No repositories match.</li>
      {/each}
    </ul>
    {#if error}<p class="error">{error}</p>{/if}
    <div class="keys">
      <span><kbd>↑↓</kbd> move</span>
      <span><kbd>↵</kbd> add</span>
      <span><kbd>⌫</kbd> remove last</span>
      <span><kbd>esc</kbd> cancel</span>
      <span class="create"><kbd>⌘↵</kbd> create</span>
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
    width: min(560px, calc(100vw - 32px));
    display: flex;
    flex-direction: column;
    border: 1px solid #2a2a2a;
    border-radius: 10px;
    background: #161616;
    overflow: hidden;
    outline: none;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px 16px;
    border-bottom: 1px solid #222222;
  }

  label {
    font-size: 12px;
    color: #8c8c8c;
  }

  input {
    padding: 0;
    border: 0;
    background: transparent;
    color: #e6e6e6;
    font: inherit;
    font-size: 14px;
    outline: none;
  }

  input::placeholder {
    color: #5c5c5c;
  }

  .mono {
    font-family: Menlo, monospace;
    font-size: 13px;
  }

  .picker {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .picker input {
    flex: 1;
    min-width: 120px;
  }

  .chip {
    padding: 2px 8px;
    border: 0;
    border-radius: 4px;
    background: #262626;
    color: #e6e6e6;
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  .results {
    list-style: none;
    margin: 0;
    padding: 6px;
    max-height: 260px;
    overflow-y: auto;
  }

  .results button {
    width: 100%;
    display: flex;
    align-items: baseline;
    gap: 12px;
    padding: 6px 10px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: #e6e6e6;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .results button.highlighted {
    background: #222222;
  }

  .repo-path {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: Menlo, monospace;
    font-size: 12px;
    color: #6e6e6e;
    text-align: right;
  }

  .hit {
    color: #8ab4f8;
  }

  .empty {
    padding: 6px 10px;
    color: #6e6e6e;
  }

  .error {
    margin: 0;
    padding: 8px 16px;
    color: #f08a80;
    font-size: 12px;
  }

  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    padding: 10px 16px;
    border-top: 1px solid #222222;
    font-size: 12px;
    color: #6e6e6e;
  }

  .create {
    margin-left: auto;
  }

  kbd {
    font-family: Menlo, monospace;
    font-size: 11px;
    color: #8c8c8c;
  }
</style>
