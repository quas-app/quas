<!--
  Picks repositories by browsing directories (F10): the path's directory is
  listed, and the text after its last `/` narrows the list. `→` at the end of
  the path completes the highlighted entry, `↵` chooses a repository or opens
  a directory, and Backspace right after a `/` goes up. `→` on a repository
  lists its branches after an `@` (F12); `↵` there chooses the repository to
  start from that branch. Chosen repositories show as chips. The dialog calls `move` for `↑` `↓`, so they work wherever
  focus is.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { tip } from "$lib/tooltip";
  import { parentPath, splitPath, splitStart } from "$lib/paths";
  import { holdsRepository, listDirectory, repoBranches, type BranchEntry, type DirEntry, type Repo } from "$lib/workspaces";

  type Props = {
    id: string;
    /** The path the picker starts at, ending in `/`. */
    start: string;
    chosen: Repo[];
    /** Paths of repositories that cannot be chosen: already in the workspace. */
    taken?: string[];
    disabled: boolean;
    error?: string;
    /** Called when the chosen repositories change. */
    onChange?: () => void;
  };

  let { id, start, chosen = $bindable(), taken = [], disabled, error, onChange }: Props = $props();

  // svelte-ignore state_referenced_locally
  let path = $state(start);
  let highlighted = $state(0);
  // An entry to highlight once the path's directory is listed: the one just
  // left by going up.
  let returnTo = $state<string | null>(null);
  let listing = $state<{ dir: string; entries: DirEntry[] | null; error: string | null }>({
    dir: "",
    entries: null,
    error: null,
  });
  // The listed directory's subdirectories found to lead to a repository,
  // and how many are still being looked in (F10-7).
  let leads = $state<{ dir: string; paths: string[]; pending: number }>({ dir: "", paths: [], pending: 0 });
  let pathInput: HTMLInputElement;
  let results: HTMLUListElement;

  // Inside a repository's branches (`<dir>/<repo>@...`), or in a directory.
  const inRepo = $derived(splitStart(path));
  const split = $derived(inRepo ? { dir: inRepo.dir, partial: "" } : splitPath(path));

  // List the path's directory whenever it changes. Answers for a directory
  // that is no longer the path's are dropped.
  $effect(() => {
    const dir = split?.dir;
    if (!dir || dir === listing.dir) return;
    listing = { dir, entries: null, error: null };
    leads = { dir, paths: [], pending: 0 };
    listDirectory(dir).then(
      (entries) => {
        if (listing.dir !== dir) return;
        listing = { dir, entries, error: null };
        lookIn(dir, entries);
      },
      (cause) => {
        if (listing.dir === dir) listing = { dir, entries: null, error: String(cause) };
      },
    );
  });

  /**
   * Looks in each directory of `entries` for a repository, in the background,
   * showing each one found to hold one, a highlight moved down staying on
   * its entry as the list grows (F10-7).
   */
  function lookIn(dir: string, entries: DirEntry[]) {
    const directories = entries.filter((entry) => entry.kind === "directory");
    leads = { dir, paths: [], pending: directories.length };
    for (const entry of directories) {
      const found = (yes: boolean) => {
        if (leads.dir !== dir) return;
        // A highlight moved off the top stays on its entry; at the top, the
        // top it stays.
        const name = highlighted > 0 ? candidates[highlighted]?.name : undefined;
        leads = { dir, paths: yes ? [...leads.paths, entry.path] : leads.paths, pending: leads.pending - 1 };
        const at = name === undefined ? -1 : candidates.findIndex((candidate) => candidate.name === name);
        if (at >= 0) highlighted = at;
      };
      holdsRepository(entry.path).then(found, () => found(false));
    }
  }

  /** Whether `entry` is listed: a repository, or a directory leading to one (F10-7). */
  function leadsToRepository(entry: DirEntry): boolean {
    return entry.kind === "repository" || (leads.dir === listing.dir && leads.paths.includes(entry.path));
  }

  /** The entries shown for `partial`: hidden ones only when it starts with `.`. */
  function visible(entries: DirEntry[], partial: string): DirEntry[] {
    const prefix = partial.toLowerCase();
    return entries.filter(
      (entry) =>
        (partial.startsWith(".") || !entry.name.startsWith(".")) && entry.name.toLowerCase().startsWith(prefix),
    );
  }

  const candidates = $derived(
    !inRepo && split && listing.dir === split.dir && listing.entries
      ? visible(listing.entries.filter(leadsToRepository), split.partial)
      : [],
  );

  // The repository whose branches are listed, once its directory is.
  const repo = $derived(
    inRepo && listing.dir === inRepo.dir
      ? (listing.entries?.find((entry) => entry.kind === "repository" && entry.name === inRepo.name) ?? null)
      : null,
  );
  let branchListing = $state<{ path: string; entries: BranchEntry[] | null; error: string | null }>({
    path: "",
    entries: null,
    error: null,
  });

  $effect(() => {
    const wanted = repo?.path;
    if (!wanted || wanted === branchListing.path) return;
    branchListing = { path: wanted, entries: null, error: null };
    repoBranches(wanted).then(
      (entries) => {
        if (branchListing.path === wanted) branchListing = { path: wanted, entries, error: null };
      },
      (cause) => {
        if (branchListing.path === wanted) branchListing = { path: wanted, entries: null, error: String(cause) };
      },
    );
  });

  /**
   * One row of a repository's branches: a branch, or a group of branches
   * sharing the next `/` segment, which opens like a directory.
   */
  type BranchItem = { label: string; full: string; group: boolean; updated: number; branch: BranchEntry | null };

  /** A branch as a row of its own, by its whole name. */
  const whole = (branch: BranchEntry): BranchItem => ({ label: branch.name, full: branch.name, group: false, updated: branch.updated, branch });

  /** The default branch first, then the checkout's own, each once. */
  const pinned = (entries: BranchEntry[]) => [...entries.filter((branch) => branch.default), ...entries.filter((branch) => branch.current && !branch.default)];

  // The branches one `/` level at a time, as directories are listed: the
  // text after the @ up to its last / picks the level, the rest narrows it
  // by prefix, ignoring case. Most recently committed first, under the
  // default branch and the checkout's own at the top level. Text without a
  // `/` narrows by any part of the whole name instead, in one flat list.
  const branches = $derived.by(() => {
    if (!inRepo || !repo || branchListing.path !== repo.path || !branchListing.entries) return [];
    const entries = branchListing.entries;
    const words = inRepo.partial.toLowerCase();
    if (words && !words.includes("/")) {
      const matching = entries.filter((branch) => branch.name.toLowerCase().includes(words));
      const top = pinned(matching);
      return [...top, ...matching.filter((branch) => !top.includes(branch))].map(whole);
    }
    const slash = inRepo.partial.lastIndexOf("/");
    const level = inRepo.partial.slice(0, slash + 1);
    const typed = inRepo.partial.slice(slash + 1).toLowerCase();
    const items = new Map<string, BranchItem>();
    for (const branch of branchListing.entries) {
      if (!branch.name.startsWith(level)) continue;
      const rest = branch.name.slice(level.length);
      const cut = rest.indexOf("/");
      const label = cut < 0 ? rest : rest.slice(0, cut + 1);
      if (!label.toLowerCase().startsWith(typed)) continue;
      const known = items.get(label);
      if (known) known.updated = Math.max(known.updated, branch.updated);
      else
        items.set(label, {
          label,
          full: level + label,
          group: cut >= 0,
          updated: branch.updated,
          branch: cut < 0 ? branch : null,
        });
    }
    const sorted = [...items.values()].sort((a, b) => b.updated - a.updated || a.label.localeCompare(b.label));
    if (level || typed) return sorted;
    const top = pinned(entries);
    return [...top.map(whole), ...sorted.filter((item) => !top.some((branch) => branch.name === item.full))];
  });

  // An item to highlight once its level is listed: the group just left by
  // going up, or the branch just completed with →.
  let returnToGroup = $state<string | null>(null);
  $effect(() => {
    if (returnToGroup === null || branches.length === 0) return;
    const target = returnToGroup;
    // The item itself, else the group at this level it is in.
    let at = branches.findIndex((item) => item.label === target || item.full === target);
    if (at < 0) at = branches.findIndex((item) => item.group && target.startsWith(item.full));
    returnToGroup = null;
    if (at >= 0) highlighted = at;
  });

  // Where the highlight lands as a repository's branches first list: on the
  // start already chosen, else past the default branch, since → asks for
  // another (F12-3).
  let opening = $state<{ path: string; start: string | null } | null>(null);
  $effect(() => {
    if (opening === null || !repo || repo.path !== opening.path || branches.length === 0) return;
    const { start } = opening;
    opening = null;
    const at = start === null ? -1 : branches.findIndex((item) => item.full === start);
    highlighted = at >= 0 ? at : branches[0]?.branch?.default && branches.length > 1 ? 1 : 0;
  });

  /** How many entries the list shows, whichever list it is. */
  const count = $derived(inRepo ? branches.length : candidates.length);

  const message = $derived.by(() => {
    if (inRepo) {
      if (listing.dir !== inRepo.dir || !listing.entries) return listing.error;
      if (!repo) return `No repository ${inRepo.name} here.`;
      if (isTaken(repo)) return `${repo.name} is already in the workspace.`;
      if (branchListing.path !== repo.path) return null;
      if (branchListing.error) return branchListing.error;
      if (!branchListing.entries) return null;
      return branches.length > 0 ? null : "No branch matches.";
    }
    if (!split) return "Type a path, such as ~/";
    if (listing.dir !== split.dir) return null;
    if (listing.error) return listing.error;
    if (!listing.entries) return null;
    if (candidates.length > 0) return null;
    if (leads.pending > 0) return "Looking for repositories…";
    return listing.entries.some(leadsToRepository) ? "Nothing matches." : "No repositories here.";
  });

  $effect(() => {
    // After going up, highlight the directory that was left.
    if (returnTo === null || listing.entries === null || listing.dir !== split?.dir) return;
    const at = candidates.findIndex((entry) => entry.name === returnTo);
    // It may show only once looking in it finds a repository (F10-7).
    if (at < 0 && leads.pending > 0) return;
    returnTo = null;
    if (at >= 0) highlighted = at;
  });

  $effect(() => {
    // Keep the highlight on the list as it changes.
    if (highlighted >= count) highlighted = Math.max(count - 1, 0);
  });

  $effect(() => {
    // Scroll the list so the highlighted entry stays visible.
    results?.children[highlighted]?.scrollIntoView({ block: "nearest" });
  });

  export function focus() {
    pathInput.focus();
  }

  export function input(): HTMLInputElement {
    return pathInput;
  }

  /** Moves the highlight by `step` and brings focus to the path. */
  export function move(step: number) {
    highlighted = Math.min(Math.max(highlighted + step, 0), Math.max(count - 1, 0));
    pathInput.focus();
  }

  const isChosen = (entry: DirEntry) => chosen.some((repo) => repo.path === entry.path);
  const isTaken = (entry: DirEntry) => taken.includes(entry.path);

  /** Sets the path, with the cursor at its end and the highlight at `at`. */
  async function setPath(value: string, at = 0) {
    path = value;
    highlighted = at;
    await tick();
    pathInput.focus();
    pathInput.setSelectionRange(value.length, value.length);
    // WebKit leaves a changed input scrolled where it was; show the end.
    pathInput.scrollLeft = pathInput.scrollWidth;
  }

  /** Completes the path with `entry`: into a directory, or up to a repository. */
  function complete(entry: DirEntry) {
    if (!split) return;
    setPath(split.dir + entry.name + (entry.kind === "directory" ? "/" : ""));
  }

  /** The highlight on `entry` in its whole directory. */
  function indexIn(dirEntries: DirEntry[] | null, entry: DirEntry): number {
    return Math.max(visible(dirEntries ?? [], "").findIndex((other) => other.path === entry.path), 0);
  }

  /** Lists the branches of a repository, to choose where its branch starts. */
  function openBranches(entry: DirEntry) {
    if (!split || isTaken(entry)) return;
    opening = { path: entry.path, start: chosen.find((repo) => repo.path === entry.path)?.start ?? null };
    setPath(split.dir + entry.name + "@");
  }

  /** Chooses the repository to start from `branch`, its default if null. */
  function chooseStart(entry: DirEntry, branch: BranchEntry) {
    if (disabled || !inRepo || isTaken(entry)) return;
    const start = branch.default ? null : branch.name;
    const picked = { name: entry.name, path: entry.path, start };
    chosen = isChosen(entry)
      ? chosen.map((other) => (other.path === entry.path ? picked : other))
      : [...chosen, picked];
    onChange?.();
    setPath(inRepo.dir, indexIn(listing.entries, entry));
  }

  function choose(entry: DirEntry) {
    if (disabled || !split) return;
    if (entry.kind === "directory") return complete(entry);
    if (isTaken(entry)) return;
    chosen = isChosen(entry)
      ? chosen.filter((repo) => repo.path !== entry.path)
      : [...chosen, { name: entry.name, path: entry.path }];
    onChange?.();
    // Back to the whole directory, still on this repository.
    setPath(split.dir, indexIn(listing.entries, entry));
  }

  function unchoose(repo: Repo) {
    if (disabled) return;
    chosen = chosen.filter((other) => other.path !== repo.path);
    pathInput.focus();
    onChange?.();
  }

  function onInput() {
    highlighted = 0;
  }

  function onKeydown(event: KeyboardEvent) {
    if (disabled || event.isComposing || event.metaKey || event.ctrlKey || event.altKey) return;
    const atEnd = pathInput.selectionStart === path.length && pathInput.selectionEnd === path.length;
    if (inRepo) return onBranchKey(event, atEnd);
    const entry = candidates[highlighted];
    if (event.key === "Enter") {
      event.preventDefault();
      if (entry) choose(entry);
    } else if (event.key === "ArrowRight" && !event.shiftKey && atEnd && entry) {
      event.preventDefault();
      if (entry.kind === "repository") openBranches(entry);
      else complete(entry);
    } else if (event.key === "Backspace" && !event.shiftKey && atEnd && split && split.partial !== "") {
      // The text after the last /, typed or completed, goes at once: it only
      // narrows what exists. The entry highlighted stays so (F10-3).
      event.preventDefault();
      returnTo = entry?.name ?? null;
      setPath(split.dir);
    } else if (event.key === "Backspace" && !event.shiftKey && atEnd) {
      const up = parentPath(path);
      if (up === null) return;
      event.preventDefault();
      returnTo = path.slice(up.length, -1);
      setPath(up);
    }
  }

  /** Opens a group of branches, or chooses the repository to start from a branch. */
  function pickBranch(item: BranchItem) {
    if (!inRepo || !repo) return;
    if (item.branch) chooseStart(repo, item.branch);
    else setPath(`${inRepo.dir}${inRepo.name}@${item.full}`);
  }

  /** Keys while the path lists a repository's branches. */
  function onBranchKey(event: KeyboardEvent, atEnd: boolean) {
    if (!inRepo) return;
    const item = branches[highlighted];
    const head = `${inRepo.dir}${inRepo.name}@`;
    if (event.key === "Enter") {
      event.preventDefault();
      if (item) pickBranch(item);
    } else if (event.key === "ArrowRight" && !event.shiftKey && atEnd && item) {
      event.preventDefault();
      // The list narrows to names starting with this one, and sorts by date,
      // so find the branch again rather than keep its index.
      if (!item.group) returnToGroup = item.label;
      setPath(head + item.full);
    } else if (event.key === "Backspace" && !event.shiftKey && atEnd && inRepo.partial !== "" && !inRepo.partial.endsWith("/")) {
      // The text after the @ or the last /, typed or completed with →, goes
      // at once, as it only narrows the branches; the branch highlighted
      // stays so, or its group at the level left (F12-3).
      event.preventDefault();
      const level = inRepo.partial.slice(0, inRepo.partial.lastIndexOf("/") + 1);
      returnToGroup = item?.full ?? null;
      setPath(head + level);
    } else if (event.key === "Backspace" && !event.shiftKey && atEnd && inRepo.partial === "") {
      // Right after the @: back to the directory, on the repository.
      event.preventDefault();
      setPath(inRepo.dir, repo ? indexIn(listing.entries, repo) : 0);
    } else if (event.key === "Backspace" && !event.shiftKey && atEnd && inRepo.partial.endsWith("/")) {
      // Right after a / of a branch name: up one level, on the group left.
      event.preventDefault();
      const trimmed = inRepo.partial.slice(0, -1);
      const up = trimmed.slice(0, trimmed.lastIndexOf("/") + 1);
      returnToGroup = trimmed.slice(up.length) + "/";
      setPath(head + up);
    }
  }

  /** What the list says about an entry: where a chosen repository starts. */
  function label(entry: DirEntry): string {
    if (isTaken(entry)) return "in workspace";
    if (entry.kind !== "repository") return "";
    const picked = chosen.find((repo) => repo.path === entry.path);
    if (!picked) return "repo";
    return `from ${picked.start ?? "default branch"}`;
  }

  /** How long ago `seconds` was, shortly: "4 days", "3 months". */
  function ago(seconds: number): string {
    const elapsed = Math.max(0, Date.now() / 1000 - seconds);
    const units: [number, string][] = [
      [365 * 86400, "year"],
      [30 * 86400, "month"],
      [7 * 86400, "week"],
      [86400, "day"],
      [3600, "hour"],
      [60, "minute"],
    ];
    for (const [size, unit] of units) {
      const many = Math.floor(elapsed / size);
      if (many >= 1) return `${many} ${unit}${many > 1 ? "s" : ""}`;
    }
    return "just now";
  }
</script>

<div class="field">
  <label for={id}>Repositories{#if chosen.length > 0}<span class="count"> · {chosen.length} chosen</span>{/if}</label>
  {#if chosen.length > 0}
    <div class="chips">
      {#each chosen as repo (repo.path)}
        <button class="chip" tabindex="-1" onclick={() => unchoose(repo)} use:tip={`Remove ${repo.name}`}
          ><span class="check" aria-hidden="true">✓</span>{repo.name}{#if repo.start}<span class="start">@ {repo.start}</span>{/if}<span
            class="remove"
            aria-hidden="true">×</span
          ></button
        >
      {/each}
    </div>
  {/if}
  <input
    {id}
    class="mono"
    aria-label="Repositories"
    bind:this={pathInput}
    bind:value={path}
    readonly={disabled}
    aria-invalid={error ? "true" : undefined}
    aria-describedby={error ? `${id}-error` : undefined}
    oninput={onInput}
    onkeydown={onKeydown}
    autocomplete="off"
    spellcheck="false"
  />
  {#if error}<p class="error" id="{id}-error">{error}</p>{/if}
</div>
<ul class="results" aria-label={inRepo ? "Branches" : "Directory entries"} bind:this={results}>
  {#if inRepo && repo}
    {@const flat = inRepo.partial !== "" && !inRepo.partial.includes("/")}
    {@const typed = flat ? 0 : (inRepo.partial.split("/").pop() ?? "").length}
    {#each branches as item, index (item.full + (item.group ? "/" : ""))}
      <li>
        <button
          class:highlighted={index === highlighted}
          tabindex="-1"
          onclick={() => pickBranch(item)}
          onmousemove={() => (highlighted = index)}
        >
          <span class="mark"></span>
          <span class="name"><span class="hit">{item.label.slice(0, typed)}</span>{item.label.slice(typed)}</span>
          <span class="kind">{ago(item.updated)}{item.branch?.default ? " · default" : item.branch?.current ? " · current" : ""}</span>
        </button>
      </li>
    {/each}
  {/if}
  {#each candidates as entry, index (entry.path)}
    {@const typed = split?.partial.length ?? 0}
    <li>
      <!-- The list is driven by the arrow keys, so Tab skips its buttons. -->
      <button
        class:highlighted={index === highlighted}
        class:taken={isTaken(entry)}
        tabindex="-1"
        onclick={() => choose(entry)}
        onmousemove={() => (highlighted = index)}
      >
        <span class="mark">{isChosen(entry) ? "✓" : ""}</span>
        <span class="name"
          ><span class="hit">{entry.name.slice(0, typed)}</span>{entry.name.slice(typed)}{entry.kind === "directory"
            ? "/"
            : ""}</span
        >
        {#if entry.kind === "repository" && !isTaken(entry) && index === highlighted}
          <span class="kind key">→ branches</span>
        {/if}
        <span class="kind">{label(entry)}</span>
      </button>
    </li>
  {/each}
  {#if message}<li class="empty">{message}</li>{/if}
</ul>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  /* Chosen repositories stand out from the inputs around them, in the
     blue that marks them chosen in the list below. */
  .chip {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    padding: 3px 8px;
    border: 1px solid #3a5579;
    border-radius: 5px;
    background: #1c2736;
    color: #e6e6e6;
    font: inherit;
    font-size: 13px;
    cursor: pointer;
  }

  .chip:hover {
    border-color: #8ab4f8;
  }

  .chip .check {
    color: #8ab4f8;
  }

  .chip .start {
    color: #8c8c8c;
  }

  .chip .remove {
    color: #8c8c8c;
  }

  .chip:hover .remove {
    color: #e6e6e6;
  }

  .count {
    color: #8ab4f8;
  }

  .results {
    list-style: none;
    margin: 0;
    padding: 6px;
    max-height: 260px;
    /* Gives way first when the dialog is taller than the window. */
    flex-shrink: 1 !important;
    min-height: 72px;
    overflow-y: auto;
  }

  .results button {
    width: 100%;
    display: flex;
    align-items: baseline;
    gap: 8px;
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

  .results button.taken {
    color: #6e6e6e;
    cursor: default;
  }

  .mark {
    width: 1em;
    color: #8ab4f8;
  }

  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: Menlo, monospace;
    font-size: 12px;
  }

  .kind {
    font-size: 12px;
    color: #6e6e6e;
  }

  .key {
    color: #8ab4f8;
  }

  .start {
    color: #8c8c8c;
  }

  .hit {
    color: #8ab4f8;
  }

  .empty {
    padding: 6px 10px;
    color: #6e6e6e;
  }
</style>
