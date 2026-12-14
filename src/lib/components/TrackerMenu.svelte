<script lang="ts">
  // The "⋯" actions menu on a tracker row. Closes on Escape, outside click
  // and after choosing; focus goes back to the button.
  import { tick } from "svelte";

  let { trackerName, onDelete }: { trackerName: string; onDelete: () => void } = $props();

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let button: HTMLButtonElement | undefined = $state();
  let menu: HTMLDivElement | undefined = $state();

  function items(): HTMLElement[] {
    return menu ? Array.from(menu.querySelectorAll<HTMLElement>('[role="menuitem"]')) : [];
  }

  async function toggle() {
    open = !open;
    if (open) {
      await tick();
      items()[0]?.focus();
    }
  }

  function close(refocus: boolean) {
    open = false;
    if (refocus) button?.focus();
  }

  function choose(action: () => void) {
    close(true);
    action();
  }

  function onMenuKey(event: KeyboardEvent) {
    const list = items();
    const at = list.indexOf(document.activeElement as HTMLElement);
    if (event.key === "Escape") {
      event.preventDefault();
      close(true);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      list[(at + 1) % list.length]?.focus();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      list[(at - 1 + list.length) % list.length]?.focus();
    } else if (event.key === "Tab") {
      close(false);
    }
  }

  function onWindowPointerDown(event: PointerEvent) {
    if (open && root && !root.contains(event.target as Node)) close(false);
  }
</script>

<svelte:window onpointerdown={onWindowPointerDown} />

<div class="wrap" bind:this={root}>
  <button
    bind:this={button}
    type="button"
    class="more"
    aria-label={`Actions for ${trackerName}`}
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={toggle}
  >
    <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="currentColor"
      ><circle cx="5" cy="12" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle cx="19" cy="12" r="1.8" /></svg
    >
  </button>
  {#if open}
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div class="menu" role="menu" bind:this={menu} onkeydown={onMenuKey}>
      <button type="button" role="menuitem" tabindex="-1" class="danger" onclick={() => choose(onDelete)}
        >Delete tracker…</button
      >
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    flex: none;
  }
  .more {
    all: unset;
    cursor: pointer;
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: var(--hm-radius);
    color: var(--hm-text-muted);
    border: 1px solid transparent;
  }
  .more:hover,
  .more[aria-expanded="true"] {
    background: var(--hm-raised-hover);
    border-color: var(--hm-line-hover);
    color: var(--hm-text);
  }
  .more:focus-visible {
    outline: 2px solid var(--hm-accent);
    outline-offset: 2px;
  }
  .menu {
    position: absolute;
    z-index: 2;
    top: calc(100% + 6px);
    right: 0;
    width: 200px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line-strong);
    border-radius: 12px;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
  }
  .menu button {
    all: unset;
    cursor: pointer;
    display: flex;
    align-items: center;
    min-height: 40px;
    padding: 0 10px;
    border-radius: var(--hm-radius-sm);
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--hm-raised-hover);
  }
  .menu .danger {
    color: var(--hm-danger);
    font-weight: 500;
  }
</style>
