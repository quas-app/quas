<!--
  Settings (F52), its own window: what cannot be set where it is used. Its
  first section is Aide, where sources such as Slack will be connected; until
  one is, the window exists only in development builds. Closing it, with
  ⌘W or esc, closes only this window.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import "$lib/theme.css";

  // The UI's size follows the main window's (F32), which keeps it here.
  const UI_SCALE_KEY = "quas.uiScale";
  let uiScale = $state(readUiScale());

  function readUiScale(): number {
    try {
      const stored = Number(localStorage.getItem(UI_SCALE_KEY));
      return stored > 0 ? stored : 1;
    } catch {
      return 1;
    }
  }

  $effect(() => {
    document.documentElement.style.setProperty("--ui-zoom", String(uiScale));
  });

  function onKeydown(event: KeyboardEvent) {
    const close = event.key === "Escape" || (event.metaKey && !event.shiftKey && !event.altKey && !event.ctrlKey && event.code === "KeyW");
    if (!close || event.isComposing) return;
    event.preventDefault();
    getCurrentWindow().close();
  }

  onMount(() => {
    // Another window changing the size writes it; this window follows.
    const onStorage = (event: StorageEvent) => {
      if (event.key === UI_SCALE_KEY) uiScale = readUiScale();
    };
    addEventListener("storage", onStorage);
    return () => removeEventListener("storage", onStorage);
  });
</script>

<svelte:window onkeydown={onKeydown} />

<main class="settings">
  <p class="caption">Settings › Aide</p>
  <p class="empty">Sources will show here.</p>
</main>

<style>
  .settings {
    zoom: var(--ui-zoom, 1);
    padding: 16px 20px;
    -webkit-user-select: none;
    user-select: none;
  }

  .caption {
    margin: 0 0 12px;
    font-size: 12px;
    color: var(--fg-mid);
  }

  .empty {
    margin: 0;
    font-size: 12px;
    color: var(--fg-dim);
  }
</style>
