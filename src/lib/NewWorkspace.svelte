<script lang="ts">
  import { onMount } from "svelte";
  import { fuzzyMatch } from "$lib/fuzzy";
  import { workspaceNameProblem, type CreateError, type Repo } from "$lib/workspaces";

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
  // Errors shown under the input they are about; "other" under the list.
  let errors = $state<Partial<Record<CreateError["kind"], string>>>({});
  let busy = $state(false);
  let nameInput: HTMLInputElement;
  let branchInput: HTMLInputElement;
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

  function shortPath(path: string): string {
    return home && path.startsWith(home) ? "~" + path.slice(home.length) : path;
  }

  function pick(repo: Repo) {
    if (busy) return;
    delete errors.repository;
    chosen = [...chosen, repo];
    query = "";
    highlighted = 0;
    searchInput.focus();
  }

  function unpick(repo: Repo) {
    if (busy) return;
    chosen = chosen.filter((picked) => picked.path !== repo.path);
    searchInput.focus();
  }

  // Check the name as it is typed, with the same rule as creating. Answers
  // that arrive after a newer check started are dropped.
  let nameCheck = 0;
  async function checkName() {
    const check = ++nameCheck;
    const typed = name;
    const problem = typed ? await workspaceNameProblem(typed) : null;
    if (check !== nameCheck) return;
    if (problem) errors.name = problem;
    else delete errors.name;
  }

  const inputFor = (kind: CreateError["kind"]) =>
    ({ name: nameInput, branch: branchInput, repository: searchInput, other: undefined })[kind];

  /** Shows `message` under the input `kind` is about and moves focus there. */
  function fail(kind: CreateError["kind"], message: string) {
    errors = { [kind]: message };
    inputFor(kind)?.focus();
  }

  async function create() {
    if (busy) return;
    if (!name) return fail("name", "Enter a name.");
    if (chosen.length === 0) return fail("repository", "Choose at least one repository.");
    // Drop name checks still on the way; creating reports its own errors.
    nameCheck++;
    busy = true;
    errors = {};
    try {
      await onCreate(name, chosen.map((repo) => repo.path), branch);
    } catch (cause) {
      const error = cause as CreateError;
      fail(error.kind, error.message);
      busy = false;
    }
  }

  // Arrow keys move through the repositories wherever focus is in the
  // dialog, instead of scrolling the list, and bring focus to the search.
  function cancel() {
    if (!busy) onCancel();
  }

  function onKeydown(event: KeyboardEvent) {
    if (busy) {
      // Nothing to edit while creating; keep keys, Tab too, in the dialog.
      event.preventDefault();
      return;
    }
    if ((event.key === "ArrowDown" || event.key === "ArrowUp") && !event.isComposing && !event.metaKey) {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      highlighted = Math.min(Math.max(highlighted + step, 0), Math.max(candidates.length - 1, 0));
      searchInput.focus();
    } else if (event.key === "Tab") {
      // Keep focus inside the dialog: name, branch, repositories, and around.
      event.preventDefault();
      const fields = [nameInput, branchInput, searchInput];
      const at = fields.indexOf(document.activeElement as HTMLInputElement);
      const next = at < 0 ? 0 : (at + (event.shiftKey ? fields.length - 1 : 1)) % fields.length;
      fields[next].focus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (event.key === "Enter" && event.metaKey) {
      event.preventDefault();
      create();
    }
  }

  function onSearchKeydown(event: KeyboardEvent) {
    if (event.key === "Enter" && !event.metaKey && !event.isComposing) {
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
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label="New workspace"
    aria-busy={busy}
    tabindex="-1"
    onkeydown={onKeydown}
  >
    <button class="close" tabindex="-1" onclick={cancel} disabled={busy} aria-label="Close" title="Close (esc)">×</button>
    <div class="field">
      <label for="workspace-name">New workspace</label>
      <input
        id="workspace-name"
        bind:this={nameInput}
        bind:value={name}
        readonly={busy}
        oninput={checkName}
        aria-invalid={errors.name ? "true" : undefined}
        aria-describedby={errors.name ? "workspace-name-error" : undefined}
        placeholder="name, e.g. webhook-retry"
        autocomplete="off"
        spellcheck="false"
      />
      {#if errors.name}<p class="error" id="workspace-name-error">{errors.name}</p>{/if}
    </div>
    <div class="field">
      <label for="workspace-branch">Branch</label>
      <input
        id="workspace-branch"
        bind:this={branchInput}
        class="mono"
        bind:value={branch}
        readonly={busy}
        oninput={() => delete errors.branch}
        aria-invalid={errors.branch ? "true" : undefined}
        aria-describedby={errors.branch ? "workspace-branch-error" : undefined}
        placeholder={name || "same as the name"}
        autocomplete="off"
        spellcheck="false"
      />
      {#if errors.branch}<p class="error" id="workspace-branch-error">{errors.branch}</p>{/if}
    </div>
    <div class="field">
      <label for="workspace-repos">Repositories</label>
      <div class="picker">
        {#each chosen as repo (repo.path)}
          <button class="chip" tabindex="-1" onclick={() => unpick(repo)} title="Remove {repo.name}">{repo.name} ×</button>
        {/each}
        <input
          id="workspace-repos"
          bind:this={searchInput}
          bind:value={query}
          readonly={busy}
          aria-invalid={errors.repository ? "true" : undefined}
          aria-describedby={errors.repository ? "workspace-repos-error" : undefined}
          onkeydown={onSearchKeydown}
          placeholder={chosen.length ? "" : "type to search"}
          autocomplete="off"
          spellcheck="false"
        />
      </div>
      {#if errors.repository}<p class="error" id="workspace-repos-error">{errors.repository}</p>{/if}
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
    {#if errors.other}<p class="error other" role="alert">{errors.other}</p>{/if}
    <div class="footer">
      {#if busy}
        <span class="progress" role="status">
          <span class="spinner" aria-hidden="true"></span>
          Fetching and creating worktrees…
        </span>
      {:else}
        <span class="keys">
          <span><kbd>↑↓</kbd> move</span>
          <span><kbd>↵</kbd> add</span>
          <span><kbd>⌫</kbd> remove last</span>
        </span>
      {/if}
      <span class="actions">
        <button class="secondary" tabindex="-1" onclick={cancel} disabled={busy}>Cancel <kbd>esc</kbd></button>
        <button class="primary" tabindex="-1" onclick={create} disabled={busy}>
          {busy ? "Creating…" : "Create"} <kbd>⌘↵</kbd>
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
    margin: 2px 0 0;
    color: #f08a80;
    font-size: 12px;
  }

  .error.other {
    margin: 0;
    padding: 8px 16px;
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

  .primary kbd {
    color: #0f1a2a;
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

  kbd {
    font-family: Menlo, monospace;
    font-size: 11px;
    color: #8c8c8c;
  }
</style>
