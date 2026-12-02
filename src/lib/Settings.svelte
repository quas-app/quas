<!--
  Settings (F52): what cannot be set where it is used, over the whole
  window. It closes nothing under it and, closed, lifts away to show what
  was there, Aide included, as it was. Its first section is Aide, whose one
  source to connect is Slack (F50-11, ADR 0017): the user's own Slack app,
  made from a manifest, and its two tokens, tried with Slack before they are
  kept in the Keychain.
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { SLACK_APP_LIST_URL, SLACK_APPS_URL, slackManifest, tokenField, tokenProblem, type TokenField } from "$lib/slack";

  type Props = { onClose: () => void };
  let { onClose }: Props = $props();

  /** Slack's connection, as the app tells it. */
  type SlackStatus = {
    configured: boolean;
    connected: boolean;
    user: string | null;
    team: string | null;
    error: string | null;
    reason: string | null;
    class: "healing" | "user" | "other" | null;
    since: number | null;
    /** Connected, but Slack sends no events: its Enable Events is off. */
    events_off: boolean;
  };
  type Refusal = { field: TokenField | null; reason: string; message: string; class: string };

  const KEPT = "Kept in the Keychain, sent only to Slack.";

  let status = $state<SlackStatus | null>(null);
  let tokens = $state<Record<TokenField, string>>({ user: "", app: "" });
  let busy = $state(false);
  let refusal = $state<Refusal | null>(null);
  /** How the last action went, at the end of the key bar. */
  let note = $state("");
  let noteDone = $state(false);
  /** Set up, the token fields show only to replace the tokens. */
  let replacing = $state(false);
  /** Disconnecting waits for ⌘⌫ a second time. */
  let disconnectArmed = $state(false);
  let userInput = $state<HTMLInputElement>();
  let appInput = $state<HTMLInputElement>();

  const fieldsShown = $derived(status !== null && (!status.configured || replacing));
  const problems = $derived({ user: tokenProblem("user", tokens.user), app: tokenProblem("app", tokens.app) });
  const blocked = $derived(busy || Boolean(problems.user || problems.app));

  function problemOf(field: TokenField): string | null {
    return refusal?.field === field ? refusal.message : problems[field];
  }

  function say(text: string, done = false) {
    note = text;
    noteDone = done;
  }

  function fail(next: Refusal) {
    refusal = next;
    if (next.field === "user") userInput?.focus();
    else if (next.field === "app") appInput?.focus();
  }

  /** Tries both tokens with Slack; only when both work are they kept and Slack read. */
  async function connect() {
    if (blocked || !fieldsShown) return;
    if (!tokens.user.trim()) return fail({ field: "user", reason: "", message: "Paste the User OAuth Token.", class: "user" });
    if (!tokens.app.trim()) return fail({ field: "app", reason: "", message: "Paste the App-Level Token.", class: "user" });
    const wasReplacing = replacing;
    busy = true;
    refusal = null;
    say("Checking tokens with Slack…");
    try {
      const name = await invoke<string>("slack_connect", { appToken: tokens.app, userToken: tokens.user });
      tokens = { user: "", app: "" };
      replacing = false;
      say(wasReplacing ? `Replaced. Connected as @${name}.` : `Connected as @${name}. Slack messages that need you now show in Aide ⌘/.`, true);
      status = await invoke<SlackStatus>("slack_status").catch(() => status);
    } catch (error) {
      say("");
      fail(typeof error === "object" && error && "message" in error ? (error as Refusal) : { field: null, reason: "", message: String(error), class: "other" });
    } finally {
      busy = false;
    }
  }

  async function disconnect() {
    if (!status?.configured || busy) return;
    if (!disconnectArmed) {
      disconnectArmed = true;
      return;
    }
    disconnectArmed = false;
    busy = true;
    await invoke("slack_disconnect").catch(() => {});
    busy = false;
    tokens = { user: "", app: "" };
    refusal = null;
    replacing = false;
    say("Disconnected. The Slack app is kept.");
    await tick();
    userInput?.focus();
  }

  async function startReplacing() {
    replacing = true;
    refusal = null;
    await tick();
    userInput?.focus();
  }

  function copyManifest() {
    invoke("clipboard_write", { text: slackManifest() })
      .then(() => say("Manifest copied."))
      .catch((error) => fail({ field: null, reason: "", message: String(error), class: "other" }));
  }

  function openSlack() {
    invoke("open_link", { url: SLACK_APPS_URL }).catch(() => {});
  }

  function openSlackApps() {
    invoke("open_link", { url: SLACK_APP_LIST_URL }).catch(() => {});
  }

  /** A token pasted goes to the field its prefix names, trimmed. */
  function paste(event: ClipboardEvent, field: TokenField) {
    const text = event.clipboardData?.getData("text/plain")?.trim();
    if (!text) return;
    event.preventDefault();
    const target = tokenField(text) ?? field;
    tokens[target] = text;
    refusal = null;
    (target === "user" ? userInput : appInput)?.focus();
  }

  /**
   * Settings' own keys, which the page hands over while it is open: ⌘C
   * copies the manifest unless text is selected, ⌘O opens api.slack.com,
   * ⌘↵ connects, ⌘⌫ twice disconnects, and Tab moves between the fields.
   * True when it took the key.
   */
  export function onKey(event: KeyboardEvent): boolean {
    if (event.isComposing) return false;
    const inField = (event.target as Element | null)?.closest?.("input") != null;
    if (event.key !== "Meta" && disconnectArmed && !(event.metaKey && event.key === "Backspace")) disconnectArmed = false;
    if (event.key === "Tab") {
      const fields = [userInput, appInput].filter((field): field is HTMLInputElement => field !== undefined);
      if (fields.length) {
        const at = fields.indexOf(document.activeElement as HTMLInputElement);
        fields[at < 0 ? 0 : (at + (event.shiftKey ? fields.length - 1 : 1)) % fields.length].focus();
      }
      return true;
    }
    const command = event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey;
    if (!command) return false;
    if (event.code === "KeyC") {
      if (String(window.getSelection() ?? "")) return false;
      if (fieldsShown) copyManifest();
      return fieldsShown;
    }
    if (event.code === "KeyO" && fieldsShown) openSlack();
    else if (event.code === "KeyO" && status?.events_off) openSlackApps();
    else if (event.key === "Enter") {
      if (fieldsShown) connect();
      else if (status?.configured) startReplacing();
      else return false;
    }
    else if (event.key === "Backspace" && status?.configured && !inField) disconnect();
    else return false;
    return true;
  }

  onMount(() => {
    invoke<SlackStatus>("slack_status")
      .then(async (next) => {
        status = next;
        await tick();
        userInput?.focus();
      })
      .catch(() => {});
    const stop = listen<SlackStatus>("slack-status", ({ payload }) => (status = payload));
    return () => {
      stop.then((unlisten) => unlisten());
    };
  });
</script>

{#snippet path(parts: string[])}
  {#each parts as part, index (index)}{#if index}<span class="sep">›</span>{/if}{part}{/each}
{/snippet}

{#snippet field(which: TokenField, label: string, placeholder: string)}
  {@const problem = problemOf(which)}
  <span class="field">
    {#if which === "user"}
      <input id="slack-user" type="password" aria-label={label} {placeholder} bind:this={userInput} bind:value={tokens.user} readonly={busy} autocomplete="off" spellcheck="false" aria-invalid={problem ? "true" : undefined} onpaste={(event) => paste(event, "user")} oninput={() => (refusal = null)} />
    {:else}
      <input id="slack-app" type="password" aria-label={label} {placeholder} bind:this={appInput} bind:value={tokens.app} readonly={busy} autocomplete="off" spellcheck="false" aria-invalid={problem ? "true" : undefined} onpaste={(event) => paste(event, "app")} oninput={() => (refusal = null)} />
    {/if}
    {#if problem}<span class="problem">{problem}</span>{:else if tokens[which].trim()}<span class="ok" aria-label="Looks right">✓</span>{/if}
  </span>
{/snippet}

<div class="settings" role="dialog" aria-modal="true" aria-label="Settings">
  <!-- The same row as the workspace's header, with the sidebar hidden: the button, then the title (F14-2). -->
  <header class="settings-head">
    <button class="tool close" onclick={onClose}>Close <kbd>esc</kbd></button>
    <h1>Settings</h1>
  </header>
  <div class="settings-body">
    <section class="settings-section" aria-labelledby="settings-aide">
      <h2 id="settings-aide">Aide</h2>
      <p class="about">Sources that add to what Aide shows, besides agents' reports.</p>
      <p class="label">Sources</p>
      {#if status}
        <div class="source">
          <span class="source-name">Slack</span>
          <div class="source-body">
            {#if !status.configured}
              <p class="state">Not connected</p>
              <p class="line">Shows Slack messages that need you: direct messages, mentions of you or a group you're in, and replies in threads you posted in.</p>
              <p class="line">Uses a Slack app you create; Quas only reads. Some workspaces need an admin to approve the app.</p>
            {:else if status.connected && status.events_off}
              <p class="state trouble">Stopped: events off</p>
              <p class="line">Slack is connected but sends nothing. Turn on Enable Events under your app's Event Subscriptions.</p>
              <p class="actions"><button class="tool" onclick={openSlackApps}>Open Slack apps ↗ <kbd>⌘O</kbd></button></p>
            {:else if status.connected}
              <p class="state live">Connected as @{status.user ?? "you"}{status.team ? ` · ${status.team}` : ""}</p>
            {:else if status.class === "user"}
              <p class="state trouble">Stopped: {status.reason}</p>
              {#if status.error}<p class="line">{status.error}</p>{/if}
            {:else if status.error}
              <p class="state">Reconnecting…{status.since ? ` since ${new Date(status.since * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false })}` : ""}</p>
              <p class="line">{status.error}</p>
            {:else}
              <p class="state">Connecting…</p>
            {/if}

            {#if fieldsShown}
              <ol class="steps">
                <li>
                  <span class="step-title">Copy the app manifest</span>
                  <ul class="step-actions">
                    <li><button class="link" tabindex="-1" onclick={copyManifest}>Copy manifest</button> <kbd>⌘C</kbd></li>
                  </ul>
                </li>
                <li>
                  <span class="step-title">Create the app from it</span>
                  <ul class="step-actions">
                    <li><button class="link" tabindex="-1" onclick={openSlack}>Open api.slack.com ↗</button> <kbd>⌘O</kbd></li>
                    <li>{@render path(["Create New App", "Paste a manifest", "Continue"])}</li>
                    <li>{@render path(["Paste the manifest", "Next", "Create"])}</li>
                    <li class="step-note">You can rename the app before Create.</li>
                  </ul>
                </li>
                <li>
                  <span class="step-title">Install it and copy the User OAuth Token</span>
                  <ul class="step-actions">
                    <li>{@render path(["OAuth & Permissions", "Install to Workspace", "Allow"])}</li>
                    <li class="step-note">If an admin must approve, Slack shows Request to Install instead.</li>
                    <li>Copy User OAuth Token (<code>xoxp-…</code>)</li>
                  </ul>
                  {@render field("user", "User OAuth Token", replacing ? "New xoxp-…" : "xoxp-…")}
                </li>
                <li>
                  <span class="step-title">Make an App-Level Token</span>
                  <ul class="step-actions">
                    <li>{@render path(["Basic Information", "App-Level Tokens", "Generate Token and Scopes"])}</li>
                    <li>{@render path(["Any name", "Add Scope", "connections:write", "Generate"])}</li>
                    <li>Copy the token (<code>xapp-…</code>)</li>
                  </ul>
                  {@render field("app", "App-Level Token", replacing ? "New xapp-…" : "xapp-…")}
                </li>
              </ol>
              {#if refusal && !refusal.field}<p class="problem">{refusal.message}</p>{/if}
              <p class="actions">
                <button class="tool primary" onclick={connect} disabled={blocked}>{busy ? "Connecting…" : replacing ? "Replace" : "Connect"} <kbd>⌘↵</kbd></button>
              </p>
            {/if}

            {#if status.configured && !replacing}
              <p class="rules-title">What shows in Aide</p>
              <dl class="rules">
                <dt>Direct message</dt><dd>Direct and group messages to you</dd>
                <dt>Mentioned you</dt><dd>Messages that mention you or a group you're in</dd>
                <dt>Reply in your thread</dt><dd>Replies in threads you posted in or were mentioned in during the last 30 days</dd>
              </dl>
              <p class="line">Never: your own messages, bots unless they mention you, edits.</p>
              <p class="line">Not shown: channel talk that doesn't mention you.</p>
              <p class="line">What comes while Quas is closed shows when it opens again, by the same rules.</p>
              <p class="line">If messages stop arriving, Slack may have turned off events: <button class="link" tabindex="-1" onclick={openSlackApps}>api.slack.com/apps</button><span class="sep">›</span>{@render path(["your app", "Event Subscriptions", "Enable Events"])}.</p>
              <p class="actions">
                <button class="tool" onclick={startReplacing}>Replace tokens… <kbd>⌘↵</kbd></button>
                <button class="tool danger" onclick={disconnect}>{disconnectArmed ? "Press ⌘⌫ again to disconnect" : "Disconnect"} <kbd>⌘⌫</kbd></button>
              </p>
            {/if}
          </div>
        </div>
      {/if}
    </section>
  </div>
  <!-- Its keys along the bottom, as Aide's are, and how the last action went. -->
  <footer class="keybar" aria-label="Settings keys">
    {#if fieldsShown}
      <span class="hint">Copy manifest <kbd>⌘C</kbd></span>
      <span class="hint">Open api.slack.com <kbd>⌘O</kbd></span>
      <span class="hint">{replacing ? "Replace" : "Connect"} <kbd>⌘↵</kbd></span>
    {:else if status?.configured}
      {#if status.events_off}<span class="hint">Open Slack apps <kbd>⌘O</kbd></span>{/if}
      <span class="hint">Replace tokens <kbd>⌘↵</kbd></span>
      <span class="hint">Disconnect <kbd>⌘⌫</kbd></span>
    {/if}
    <span class="result" class:done={noteDone}>{note || KEPT}</span>
  </footer>
</div>

<style>
  /* Over everything, sidebar included, and opaque: nothing under it shows
     or takes a key while it is open. */
  .settings {
    position: fixed;
    inset: 0;
    z-index: 15;
    display: flex;
    flex-direction: column;
    background: var(--bg-0);
    -webkit-user-select: none;
    user-select: none;
  }

  /* As the workspace's header: its padding, line and title. */
  .settings-head {
    zoom: var(--ui-zoom, 1);
    display: flex;
    align-items: flex-start;
    gap: 0 12px;
    padding: 14px 12px 12px 20px;
    border-bottom: 1px solid var(--line);
  }

  h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--fg-strong);
  }

  /* One column from the title's left edge, as the app's lists are; not
     centered, which would read as a dialog. */
  .settings-body {
    zoom: var(--ui-zoom, 1);
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    max-width: 640px;
    padding: 20px;
  }

  h2 {
    margin: 0 0 4px;
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-strong);
  }

  .about,
  .line {
    margin: 0;
    font-size: 12px;
    color: var(--fg-mid);
  }

  .line + .line {
    margin-top: 2px;
  }

  /* As Aide's section labels. */
  .label {
    margin: 16px 0 8px;
    height: 24px;
    line-height: 24px;
    font-size: 11px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-dim);
  }

  /* A source a row: its name, then its state and what to do. */
  .source {
    display: grid;
    grid-template-columns: 120px 1fr;
    gap: 12px;
  }

  .source-name {
    font-size: 13px;
    color: var(--fg);
  }

  /* One grammar for its states; only trouble is marked, with a dot. */
  .state {
    margin: 0 0 6px;
    font-size: 13px;
    font-weight: 500;
    color: var(--fg-mid);
  }

  .state.live {
    color: var(--fg);
  }

  .state.trouble {
    color: var(--amber);
  }

  .state.trouble::before {
    content: "";
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-right: 6px;
    border-radius: 50%;
    background: currentColor;
    vertical-align: 1px;
  }

  /* A step: its number, a title saying what it gets, then one action a
     line, Slack's names as a path, then its field. */
  .steps {
    list-style: none;
    counter-reset: step;
    margin: 12px 0 0;
    padding: 0;
    display: grid;
    gap: 16px;
  }

  .steps > li {
    counter-increment: step;
    display: grid;
    grid-template-columns: 20px 1fr;
    column-gap: 8px;
  }

  .steps > li::before {
    content: counter(step);
    grid-row: 1 / span 9;
    font: 12px/18px Menlo, monospace;
    color: var(--fg-dim);
  }

  .step-title {
    grid-column: 2;
    font-size: 13px;
    font-weight: 500;
    line-height: 18px;
    color: var(--fg-strong);
  }

  .step-actions {
    grid-column: 2;
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
    display: grid;
    gap: 2px;
    font-size: 12px;
    line-height: 18px;
    color: var(--fg);
  }

  .sep {
    margin: 0 4px;
    color: var(--fg-dim);
  }

  .step-note {
    color: var(--fg-dim);
  }

  code {
    font-family: Menlo, monospace;
    font-size: 11px;
  }

  .field {
    grid-column: 2;
    display: grid;
    grid-template-columns: minmax(0, 360px) auto;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
  }

  input {
    padding: 4px 8px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    background: var(--bg-1);
    color: var(--fg-strong);
    font: 12px Menlo, monospace;
    outline: none;
    -webkit-user-select: text;
    user-select: text;
  }

  input:focus {
    border-color: var(--accent);
  }

  input[aria-invalid="true"] {
    border-color: var(--danger);
  }

  .ok {
    color: var(--success);
  }

  .problem {
    color: var(--danger);
    font-size: 12px;
  }

  .field .problem {
    grid-column: 1 / -1;
  }

  p.problem {
    margin: 8px 0 0;
  }

  .actions {
    display: flex;
    gap: 6px;
    margin: 12px 0 0 -8px;
  }

  .rules-title {
    margin: 12px 0 4px;
    font-size: 12px;
    color: var(--fg);
  }

  .rules {
    display: grid;
    grid-template-columns: 140px 1fr;
    gap: 2px 12px;
    margin: 0 0 8px;
    font-size: 12px;
  }

  .rules dt {
    color: var(--fg);
  }

  .rules dd {
    margin: 0;
    color: var(--fg-mid);
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-soft);
    font: inherit;
    cursor: pointer;
  }

  .link:hover {
    text-decoration: underline;
  }

  kbd {
    font-family: Menlo, monospace;
    font-size: 11px;
    color: var(--fg);
  }

  /* Its keys, as Aide's key bar shows them, the result last. */
  .keybar {
    zoom: var(--ui-zoom, 1);
    display: flex;
    align-items: center;
    gap: 14px;
    height: 32px;
    padding: 0 20px;
    border-top: 1px solid var(--line);
    font-size: 11px;
    color: var(--fg-dim);
    white-space: nowrap;
    overflow: hidden;
  }

  .keybar kbd {
    color: var(--fg);
  }

  .result {
    margin-left: auto;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .result.done {
    color: var(--success);
  }

  /* The tool buttons' one look (F33-8), as in the main page. */
  .tool {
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
  }

  .tool.primary {
    color: var(--fg-strong);
  }

  .tool:disabled {
    opacity: 0.5;
    cursor: default;
  }

  /* Its text starts at the header's padding, as Show sidebar's does. */
  .tool.close {
    margin: -4px 0 0 -8px;
  }

  .tool:hover:not(:disabled) {
    background: var(--bg-2);
  }

  .tool.danger:hover {
    color: var(--danger);
  }

  .tool:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
</style>
