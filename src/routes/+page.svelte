<script lang="ts">
  import { onMount } from "svelte";
  import { mountTerminal } from "$lib/terminal";

  let container: HTMLDivElement;

  onMount(() => mountTerminal(container));
</script>

<div class="terminal" bind:this={container}></div>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    height: 100%;
    background: #111111;
    overflow: hidden;
  }

  .terminal {
    position: fixed;
    inset: 0;
    padding: 8px 0 0 12px;
  }
</style>
