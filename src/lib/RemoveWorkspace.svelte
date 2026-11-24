<script lang="ts">
  import Dialog from "$lib/Dialog.svelte";
  import { uncommittedRepos, type ActionError, type Workspace } from "$lib/workspaces";

  type Props = {
    workspace: Workspace;
    /** Repositories with uncommitted changes, checked when the dialog opened. */
    uncommitted: string[];
    onRemove: (force: boolean) => Promise<void>;
    onCancel: () => void;
  };

  let { workspace, uncommitted, onRemove, onCancel }: Props = $props();

  let busy = $state(false);
  let error = $state<string | null>(null);
  // Read again when removing finds changes made after the dialog opened.
  let found = $state<string[] | null>(null);

  const dirty = $derived(found ?? uncommitted);
  const losesChanges = $derived(dirty.length > 0);

  async function remove() {
    if (busy) return;
    busy = true;
    error = null;
    try {
      // Only discard changes the dialog has shown: changes made elsewhere
      // since then stop the removal and are shown instead.
      if (losesChanges) {
        const now = await uncommittedRepos(workspace.name);
        if (now.some((repo) => !dirty.includes(repo))) {
          found = now;
          busy = false;
          return;
        }
      }
      await onRemove(losesChanges);
    } catch (cause) {
      const failure = cause as ActionError;
      if (failure.kind === "uncommitted") found = await uncommittedRepos(workspace.name).catch(() => dirty);
      else error = failure.message;
      busy = false;
    }
  }
</script>

<Dialog
  label="Remove {workspace.name}"
  {busy}
  progress="Removing worktrees…"
  primary={losesChanges ? "Remove and discard changes" : "Remove"}
  primaryBusy="Removing…"
  danger
  fields={() => []}
  onPrimary={remove}
  {onCancel}
>
  <div class="field">
    <span class="caption">Remove workspace</span>
    <span class="title">{workspace.name}</span>
  </div>
  <div class="body">
    <p>Its worktrees and directory are removed and its terminal is closed. A branch is deleted too, unless it has commits found on no other branch.</p>
    <ul>
      {#each workspace.repos as repo (repo.name)}
        <li>
          <span class="mono">{repo.name}</span>
          <span class="branch">{repo.branch}</span>
          {#if dirty.includes(repo.name)}<span class="dirty">uncommitted changes</span>{/if}
        </li>
      {/each}
    </ul>
    {#if losesChanges}
      <p class="warning" role="alert">
        Uncommitted changes in {dirty.join(", ")} will be lost. Removing discards them.
      </p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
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
