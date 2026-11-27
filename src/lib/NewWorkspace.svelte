<script lang="ts">
  import { onMount } from "svelte";
  import Dialog from "$lib/Dialog.svelte";
  import RepoPicker from "$lib/RepoPicker.svelte";
  import { arrowStep } from "$lib/keys";
  import { branchProblem, repoSpec, workspaceNameProblem, type ActionError, type Repo } from "$lib/workspaces";

  type Props = {
    onCreate: (name: string, repos: string[], branch: string) => Promise<void>;
    onCancel: () => void;
  };

  let { onCreate, onCancel }: Props = $props();

  let name = $state("");
  let branch = $state("");
  let chosen = $state<Repo[]>([]);
  // Errors shown under the input they are about; "other" above the footer.
  let errors = $state<Partial<Record<ActionError["kind"], string>>>({});
  let busy = $state(false);
  let nameInput = $state<HTMLInputElement>();
  let branchInput = $state<HTMLInputElement>();
  let picker = $state<RepoPicker>();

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

  // Warn about a branch that already exists while the dialog is filled in.
  // Creating checks again after fetching. Older answers are dropped.
  let branchWarning = $state<string | null>(null);
  let branchCheck = 0;
  $effect(() => {
    const repos = chosen.map(repoSpec);
    const wanted = branch.trim() || (errors.name ? "" : name);
    const check = ++branchCheck;
    if (repos.length === 0 || !wanted) {
      branchWarning = null;
      return;
    }
    branchProblem(repos, wanted).then((problem) => {
      if (check === branchCheck) branchWarning = problem;
    });
  });

  /** Shows `message` under the input `kind` is about and moves focus there. */
  function fail(kind: ActionError["kind"], message: string) {
    errors = { [kind]: message };
    if (kind === "name") nameInput?.focus();
    else if (kind === "branch") branchInput?.focus();
    else if (kind === "repository") picker?.focus();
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
      await onCreate(name, chosen.map(repoSpec), branch);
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

  onMount(() => nameInput?.focus());
</script>

<Dialog
  blocked={Boolean(branchWarning || errors.name)}
  label="New workspace"
  {busy}
  progress="Fetching and creating worktrees…"
  primary="Create"
  primaryBusy="Creating…"
  fields={() => [nameInput, picker?.input(), branchInput]}
  onPrimary={create}
  {onCancel}
  {onKey}
>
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
  <RepoPicker
    bind:this={picker}
    bind:chosen
    id="workspace-repos"
    start="~/"
    disabled={busy}
    error={errors.repository}
    onChange={() => delete errors.repository}
  />
  <div class="field">
    <label for="workspace-branch">New branch</label>
    <input
      id="workspace-branch"
      bind:this={branchInput}
      class="mono"
      bind:value={branch}
      readonly={busy}
      oninput={() => delete errors.branch}
      aria-invalid={errors.branch || branchWarning ? "true" : undefined}
      aria-describedby={errors.branch || branchWarning ? "workspace-branch-error" : undefined}
      placeholder={name || "same as the name"}
      autocomplete="off"
      spellcheck="false"
    />
    {#if errors.branch || branchWarning}
      <p class="error" id="workspace-branch-error">
        {errors.branch ?? branchWarning}{#if !branch.trim() && !errors.branch}. With nothing typed here, the new branch takes
          the workspace's name.{/if}
      </p>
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
