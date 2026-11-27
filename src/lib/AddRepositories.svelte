<script lang="ts">
  import { onMount } from "svelte";
  import Dialog from "$lib/Dialog.svelte";
  import RepoPicker from "$lib/RepoPicker.svelte";
  import { arrowStep } from "$lib/keys";
  import { commonParent } from "$lib/paths";
  import { branchProblem, repoSpec, type ActionError, type Repo, type Workspace } from "$lib/workspaces";

  type Props = {
    workspace: Workspace;
    /** The home directory, written as ~ in paths. */
    home: string;
    onAdd: (repos: string[], branch: string) => Promise<void>;
    onCancel: () => void;
  };

  let { workspace, home, onAdd, onCancel }: Props = $props();

  let branch = $state("");
  let chosen = $state<Repo[]>([]);
  let errors = $state<Partial<Record<ActionError["kind"], string>>>({});
  let busy = $state(false);
  let branchInput = $state<HTMLInputElement>();
  let picker = $state<RepoPicker>();

  // Repositories already in the workspace cannot be added again. Browsing
  // starts where they are.
  const sources = $derived(workspace.repos.map((repo) => repo.source));
  // svelte-ignore state_referenced_locally
  const start = commonParent(sources, home);

  // The branch new worktrees get when none is given: the one the workspace's
  // worktrees share, as `quas add` picks it.
  const sharedBranch = $derived.by(() => {
    const branches = new Set(workspace.repos.map((repo) => repo.branch));
    return branches.size === 1 ? [...branches][0] : null;
  });

  // Warn about a branch that already exists while the dialog is filled in.
  // Creating checks again after fetching. Older answers are dropped.
  let branchWarning = $state<string | null>(null);
  let branchCheck = 0;
  $effect(() => {
    const repos = chosen.map(repoSpec);
    const wanted = branch.trim() || sharedBranch;
    const check = ++branchCheck;
    if (repos.length === 0 || !wanted) {
      branchWarning = null;
      return;
    }
    branchProblem(repos, wanted).then((problem) => {
      if (check === branchCheck) branchWarning = problem;
    });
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
      await onAdd(chosen.map(repoSpec), branch);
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
  blocked={Boolean(branchWarning)}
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
    {start}
    taken={sources}
    disabled={busy}
    error={errors.repository}
    onChange={() => delete errors.repository}
  />
  <div class="field">
    {#if sharedBranch}
      <span class="caption">New branch</span>
      <span class="mono">{sharedBranch}</span>
    {:else}
      <label for="add-branch">New branch</label>
      <input
        id="add-branch"
        bind:this={branchInput}
        class="mono"
        bind:value={branch}
        readonly={busy}
        oninput={() => delete errors.branch}
        aria-invalid={errors.branch || branchWarning ? "true" : undefined}
        aria-describedby={errors.branch || branchWarning ? "add-branch-error" : undefined}
        placeholder="required: the worktrees are on different branches"
        autocomplete="off"
        spellcheck="false"
      />
    {/if}
    {#if errors.branch || branchWarning}
      <p class="error" id="add-branch-error">{errors.branch ?? branchWarning}</p>
    {:else}
      <p class="note">Starts from each repository's default branch, or the branch chosen with →.</p>
    {/if}
  </div>
  {#if errors.other}<p class="error other" role="alert">{errors.other}</p>{/if}
  {#snippet hints()}
    <span>Move <kbd>↑↓</kbd></span>
    <span>Open <kbd>→</kbd></span>
    <span>Choose <kbd>↵</kbd></span>
    <span>Up <kbd>⌫</kbd></span>
  {/snippet}
</Dialog>

<style>
  .title {
    font-size: 14px;
    font-weight: 600;
  }
</style>
