<script lang="ts">
  import Dialog from "$lib/Dialog.svelte";
  import { arrowStep } from "$lib/keys";
  import { uncommittedRepos, type ActionError, type Workspace } from "$lib/workspaces";

  type Props = {
    workspace: Workspace;
    /** Repositories with uncommitted changes, checked when the dialog opened. */
    uncommitted: string[];
    onRemove: (repos: string[], force: boolean) => Promise<void>;
    onCancel: () => void;
  };

  let { workspace, uncommitted, onRemove, onCancel }: Props = $props();

  let picked = $state<string[]>([]);
  let highlighted = $state(0);
  let busy = $state(false);
  let error = $state<string | null>(null);
  // Read again when removing finds changes made after the dialog opened.
  let found = $state<string[] | null>(null);

  const dirty = $derived(found ?? uncommitted);
  const losing = $derived(picked.filter((repo) => dirty.includes(repo)));
  const all = $derived(picked.length === workspace.repos.length);

  function toggle(repo: string) {
    if (busy) return;
    error = null;
    picked = picked.includes(repo) ? picked.filter((name) => name !== repo) : [...picked, repo];
  }

  async function remove() {
    if (busy) return;
    if (picked.length === 0) return void (error = "Choose the repositories to remove.");
    if (all) return void (error = "That would leave the workspace without repositories. Remove the workspace instead (⌘⌫).");
    busy = true;
    error = null;
    try {
      // Only discard changes the dialog has shown: changes made elsewhere
      // since then stop the removal and are shown instead.
      if (losing.length > 0) {
        const now = await uncommittedRepos(workspace.name);
        if (now.some((repo) => picked.includes(repo) && !dirty.includes(repo))) {
          found = now;
          busy = false;
          return;
        }
      }
      await onRemove(picked, losing.length > 0);
    } catch (cause) {
      const failure = cause as ActionError;
      if (failure.kind === "uncommitted") found = await uncommittedRepos(workspace.name).catch(() => dirty);
      else error = failure.message;
      busy = false;
    }
  }

  function onKey(event: KeyboardEvent): boolean {
    const step = arrowStep(event);
    if (step !== 0) {
      event.preventDefault();
      highlighted = Math.min(Math.max(highlighted + step, 0), workspace.repos.length - 1);
      return true;
    }
    if (event.key === " " && !event.metaKey) {
      event.preventDefault();
      const repo = workspace.repos[highlighted];
      if (repo) toggle(repo.name);
      return true;
    }
    return false;
  }
</script>

<Dialog
  label="Remove repositories from {workspace.name}"
  {busy}
  progress="Removing worktrees…"
  primary={losing.length > 0 ? "Remove and discard changes" : "Remove"}
  primaryBusy="Removing…"
  danger
  fields={() => []}
  onPrimary={remove}
  {onCancel}
  {onKey}
>
  <div class="field">
    <span class="caption">Remove repositories from</span>
    <span class="title">{workspace.name}</span>
  </div>
  <div class="body">
    <p>Their worktrees are removed, and the workspace keeps the rest. A branch is deleted too, unless it has commits found on no other branch.</p>
    <ul aria-label="Repositories">
      {#each workspace.repos as repo, index (repo.name)}
        <li>
          <!-- Driven by ↑↓ and Space, so Tab skips the rows. -->
          <button
            class:highlighted={index === highlighted}
            role="checkbox"
            aria-checked={picked.includes(repo.name)}
            tabindex="-1"
            onclick={() => toggle(repo.name)}
            onmousemove={() => (highlighted = index)}
          >
            <span class="box" aria-hidden="true">{picked.includes(repo.name) ? "✓" : ""}</span>
            <span class="mono">{repo.name}</span>
            <span class="branch">{repo.branch}</span>
            {#if dirty.includes(repo.name)}<span class="dirty">uncommitted changes</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
    {#if losing.length > 0}
      <p class="warning" role="alert">
        Uncommitted changes in {losing.join(", ")} will be lost. Removing discards them.
      </p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
  {#snippet hints()}
    <span><kbd>↑↓</kbd> move</span>
    <span><kbd>space</kbd> choose</span>
  {/snippet}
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
    gap: 2px;
  }

  li button {
    width: 100%;
    display: flex;
    gap: 10px;
    align-items: baseline;
    padding: 5px 8px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: #e6e6e6;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  li button.highlighted {
    background: #222222;
  }

  .box {
    flex: 0 0 14px;
    height: 14px;
    border: 1px solid #5c5c5c;
    border-radius: 3px;
    font-size: 11px;
    line-height: 14px;
    text-align: center;
    color: #f08a80;
    align-self: center;
  }

  .branch {
    font-family: Menlo, monospace;
    font-size: 12px;
    color: #8c8c8c;
  }

  .dirty {
    font-size: 12px;
    color: #e3b341;
  }

  .warning {
    color: #e3b341;
  }
</style>
