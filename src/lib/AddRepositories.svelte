<script lang="ts">
  import { onMount } from "svelte";
  import Dialog from "$lib/Dialog.svelte";
  import RepoPicker from "$lib/RepoPicker.svelte";
  import { arrowStep } from "$lib/keys";
  import type { ActionError, Repo, Workspace } from "$lib/workspaces";

  type Props = {
    workspace: Workspace;
    repos: Repo[];
    /** Shown as ~ in repository paths. */
    home: string;
    onAdd: (repos: string[], branch: string) => Promise<void>;
    onCancel: () => void;
  };

  let { workspace, repos, home, onAdd, onCancel }: Props = $props();

  let branch = $state("");
  let chosen = $state<Repo[]>([]);
  let errors = $state<Partial<Record<ActionError["kind"], string>>>({});
  let busy = $state(false);
  let branchInput = $state<HTMLInputElement>();
  let picker = $state<RepoPicker>();

  // Repositories already in the workspace cannot be added again.
  const available = $derived(repos.filter((repo) => !workspace.repos.some((own) => own.source === repo.path)));

  // The branch new worktrees get when none is given: the one the workspace's
  // worktrees share, as `quas add` picks it.
  const sharedBranch = $derived.by(() => {
    const branches = new Set(workspace.repos.map((repo) => repo.branch));
    return branches.size === 1 ? [...branches][0] : null;
  });

  function fail(kind: ActionError["kind"], message: string) {
    errors = { [kind]: message };
    if (kind === "branch") branchInput?.focus();
    else if (kind === "repository") picker?.focus();
  }

  async function add() {
    if (busy) return;
    if (chosen.length === 0) return fail("repository", "Choose at least one repository.");
    busy = true;
    errors = {};
    try {
      await onAdd(chosen.map((repo) => repo.path), branch);
    } catch (cause) {
      const error = cause as ActionError;
      fail(error.kind, error.message);
      busy = false;
    }
  }

  function onKey(event: KeyboardEvent): boolean {
    const step = arrowStep(event);
    if (step === 0) return false;
    event.preventDefault();
    picker?.move(step);
    return true;
  }

  onMount(() => picker?.focus());
</script>

<Dialog
  label="Add repositories to {workspace.name}"
  {busy}
  progress="Fetching and creating worktrees…"
  primary="Add"
  primaryBusy="Adding…"
  fields={() => [picker?.input(), branchInput]}
  onPrimary={add}
  {onCancel}
  {onKey}
>
  <div class="field">
    <span class="caption">Add repositories to</span>
    <span class="title">{workspace.name}</span>
  </div>
  <RepoPicker
    bind:this={picker}
    bind:chosen
    id="add-repos"
    repos={available}
    {home}
    disabled={busy}
    error={errors.repository}
    onChange={() => delete errors.repository}
  />
  <div class="field branch">
    <label for="add-branch">Branch</label>
    <input
      id="add-branch"
      bind:this={branchInput}
      class="mono"
      bind:value={branch}
      readonly={busy}
      oninput={() => delete errors.branch}
      aria-invalid={errors.branch ? "true" : undefined}
      aria-describedby={errors.branch ? "add-branch-error" : undefined}
      placeholder={sharedBranch ?? "required: the worktrees are on different branches"}
      autocomplete="off"
      spellcheck="false"
    />
    {#if errors.branch}<p class="error" id="add-branch-error">{errors.branch}</p>{/if}
  </div>
  {#if errors.other}<p class="error other" role="alert">{errors.other}</p>{/if}
  {#snippet hints()}
    <span><kbd>↑↓</kbd> move</span>
    <span><kbd>↵</kbd> add</span>
    <span><kbd>⌫</kbd> remove last</span>
  {/snippet}
</Dialog>

<style>
  .title {
    font-size: 14px;
    font-weight: 600;
  }

  .branch {
    border-top: 1px solid #222222;
  }
</style>
