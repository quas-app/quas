<!--
  Picks repositories by fuzzy search: chosen ones show as chips, matches as a
  list. Typing filters, `↵` adds the highlighted match, Backspace in an empty
  search removes the last chip. The dialog calls `move` for the arrow keys,
  so they work wherever focus is.
-->
<script lang="ts">
  import { fuzzyMatch } from "$lib/fuzzy";
  import type { Repo } from "$lib/workspaces";

  type Props = {
    id: string;
    repos: Repo[];
    /** Shown as ~ in repository paths. */
    home: string;
    chosen: Repo[];
    disabled: boolean;
    error?: string;
    /** Called when the chosen repositories change. */
    onChange?: () => void;
  };

  let { id, repos, home, chosen = $bindable(), disabled, error, onChange }: Props = $props();

  let query = $state("");
  let highlighted = $state(0);
  let searchInput: HTMLInputElement;
  let results: HTMLUListElement;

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

  $effect(() => {
    // Scroll the list so the highlighted repository stays visible.
    results?.children[highlighted]?.scrollIntoView({ block: "nearest" });
  });

  export function focus() {
    searchInput.focus();
  }

  export function input(): HTMLInputElement {
    return searchInput;
  }

  /** Moves the highlight by `step` and brings focus to the search. */
  export function move(step: number) {
    highlighted = Math.min(Math.max(highlighted + step, 0), Math.max(candidates.length - 1, 0));
    searchInput.focus();
  }

  function shortPath(path: string): string {
    return home && path.startsWith(home) ? "~" + path.slice(home.length) : path;
  }

  function pick(repo: Repo) {
    if (disabled) return;
    chosen = [...chosen, repo];
    query = "";
    highlighted = 0;
    searchInput.focus();
    onChange?.();
  }

  function unpick(repo: Repo) {
    if (disabled) return;
    chosen = chosen.filter((picked) => picked.path !== repo.path);
    searchInput.focus();
    onChange?.();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Enter" && !event.metaKey && !event.isComposing) {
      event.preventDefault();
      const item = candidates[highlighted];
      if (item) pick(item.repo);
    } else if (event.key === "Backspace" && query === "" && chosen.length > 0) {
      event.preventDefault();
      unpick(chosen[chosen.length - 1]);
    }
  }
</script>

<div class="field">
  <label for={id}>Repositories</label>
  <div class="picker">
    {#each chosen as repo (repo.path)}
      <button class="chip" tabindex="-1" onclick={() => unpick(repo)} title="Remove {repo.name}">{repo.name} ×</button>
    {/each}
    <input
      {id}
      bind:this={searchInput}
      bind:value={query}
      readonly={disabled}
      aria-invalid={error ? "true" : undefined}
      aria-describedby={error ? `${id}-error` : undefined}
      onkeydown={onKeydown}
      placeholder={chosen.length ? "" : "type to search"}
      autocomplete="off"
      spellcheck="false"
    />
  </div>
  {#if error}<p class="error" id="{id}-error">{error}</p>{/if}
</div>
<ul class="results" aria-label="Matching repositories" bind:this={results}>
  {#each candidates as item, index (item.repo.path)}
    <li>
      <!-- The list is driven by the arrow keys, so Tab skips its buttons. -->
      <button
        class:highlighted={index === highlighted}
        tabindex="-1"
        onclick={() => pick(item.repo)}
        onmousemove={() => (highlighted = index)}
      >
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

<style>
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
</style>
