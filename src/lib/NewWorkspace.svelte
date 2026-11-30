<script lang="ts">
  import { onMount, tick } from "svelte";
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
  /** The new branch's name shows as a line, opened to rename it (F11-3). */
  let renaming = $state(false);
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
    else if (kind === "branch") openRename();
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

  /** Opens the branch's name to rename it, filled with the name it would take. */
  async function openRename() {
    if (busy) return;
    if (!renaming) {
      branch = branch.trim() || name;
      renaming = true;
    }
    await tick();
    branchInput?.focus();
    branchInput?.select();
  }

  /** Folds the branch back into a line, taking the workspace's name again. */
  function closeRename() {
    renaming = false;
    branch = "";
    delete errors.branch;
    nameInput?.focus();
  }

  function onKey(event: KeyboardEvent): boolean {
    // ⌘B renames the new branch; esc in its field folds it back.
    if (event.metaKey && !event.shiftKey && !event.altKey && !event.ctrlKey && event.code === "KeyB") {
      event.preventDefault();
      openRename();
      return true;
    }
    if (renaming && event.key === "Escape" && event.target === branchInput) {
      event.preventDefault();
      closeRename();
      return true;
    }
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
  fields={() => [nameInput, picker?.input(), renaming ? branchInput : undefined]}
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
  {#if renaming}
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
        <p class="error" id="workspace-branch-error">{errors.branch ?? branchWarning}</p>
      {/if}
    </div>
  {:else}
    <!-- The new branch takes the workspace's name; ⌘B renames it (F11-3). -->
    <p class="branch-line" class:warning={Boolean(errors.branch || branchWarning)}>
      {#if errors.branch || branchWarning}
        {errors.branch ?? branchWarning}
      {:else}
        New branch <span class="mono">{name || "…"}</span> · from each start
      {/if}
      <button class="rename" tabindex="-1" onclick={openRename}>Rename <kbd>⌘B</kbd></button>
    </p>
  {/if}
  {#if errors.other}<p class="error other" role="alert">{errors.other}</p>{/if}
  {#snippet hints()}
    <span>Move <kbd>↑↓</kbd></span>
    <span>Open <kbd>→</kbd></span>
    <span>Choose <kbd>↵</kbd></span>
    <span>Up <kbd>⌫</kbd></span>
    <span>Rename branch <kbd>⌘B</kbd></span>
  {/snippet}
</Dialog>

<style>
  /* The new branch as a line: its name, which the workspace's gives it, and
     a way to rename it; a branch that exists turns it into the warning. */
  .branch-line {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 0;
    padding: 10px 16px;
    border-bottom: 1px solid var(--line);
    font-size: 12px;
    color: var(--fg-mid);
  }

  .branch-line .mono {
    font-family: Menlo, monospace;
    color: var(--fg);
  }

  .branch-line.warning {
    color: var(--danger);
  }

  .rename {
    margin: -4px -8px -4px auto;
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    padding: 4px 8px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--fg-mid);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
    white-space: nowrap;
  }

  .rename:hover {
    background: var(--bg-2);
  }

  .rename kbd {
    font-family: Menlo, monospace;
    font-size: 11px;
    color: var(--fg);
  }
</style>
