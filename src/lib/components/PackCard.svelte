<script lang="ts">
  import type { PackEntry } from "../types";

  let {
    entry,
    onRemove,
    onUpdate,
    onReveal,
  }: {
    entry: Extract<PackEntry, { status: "loaded" }>;
    onRemove: () => void;
    onUpdate: () => void;
    onReveal: () => void;
  } = $props();

  let open = $state(false);

  function choose(action: () => void) {
    open = false;
    action();
  }
</script>

<li class="card">
  <div class="initial" aria-hidden="true">{entry.name.charAt(0).toUpperCase()}</div>
  <div class="body">
    <div class="title">
      <span class="name">{entry.name}</span>
      <span class="version">v{entry.version}</span>
      <span class="status"><span class="dot"></span>Loaded</span>
    </div>
    <div class="meta">
      <span>{entry.game}</span>
      <span>{entry.variantCount > 0 ? `${entry.variantCount} variants · ` : ""}{entry.stageCount} stages</span>
      <span class="mono">{entry.id} · {entry.fileName}</span>
    </div>
  </div>
  {#if entry.trackerCount > 0}
    <a class="used" href="/"
      >Used by <strong>{entry.trackerCount} {entry.trackerCount === 1 ? "tracker" : "trackers"}</strong></a
    >
  {/if}
  <button
    type="button"
    class="more"
    aria-label={`More actions for ${entry.name}`}
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={() => (open = !open)}
  >
    <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="currentColor"
      ><circle cx="5" cy="12" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle cx="19" cy="12" r="1.8" /></svg
    >
  </button>
  {#if open}
    <div class="menu" role="menu">
      <button type="button" role="menuitem" onclick={() => choose(onReveal)}>Show file in folder</button>
      <button type="button" role="menuitem" onclick={() => choose(onUpdate)}>Update from file…</button>
      <span class="sep" aria-hidden="true"></span>
      <button type="button" role="menuitem" class="danger" onclick={() => choose(onRemove)}>Remove pack…</button>
    </div>
  {/if}
</li>

<style>
  .card {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 18px;
    padding: 18px 18px 18px 20px;
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
    border-radius: var(--hm-radius-lg);
  }
  .initial {
    width: 48px;
    height: 48px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 12px;
    background: color-mix(in srgb, var(--hm-accent) 14%, var(--hm-surface));
    border: 1px solid color-mix(in srgb, var(--hm-accent) 40%, var(--hm-line));
    color: var(--hm-accent);
    font: 700 18px/1 var(--hm-font-display);
  }
  .body {
    flex: 1 1 320px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .name {
    font: 600 17px/1.2 var(--hm-font-display);
  }
  .version {
    padding: 3px 8px;
    border-radius: 6px;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    font-size: 12px;
    font-weight: 600;
    color: var(--hm-text-muted);
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--hm-accent);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--hm-accent);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    color: var(--hm-text-muted);
    font-size: 13px;
  }
  .mono {
    font: 12px/1.4 ui-monospace, "JetBrains Mono", monospace;
    color: var(--hm-text-dim);
  }
  .used {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 36px;
    padding: 0 12px;
    border-radius: var(--hm-radius-sm);
    background: var(--hm-raised);
    color: var(--hm-text);
    text-decoration: none;
    font-size: 13px;
    font-weight: 500;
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
  .menu {
    position: absolute;
    z-index: 2;
    top: 66px;
    right: 18px;
    width: 220px;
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
  .menu button:hover {
    background: var(--hm-raised-hover);
  }
  .menu .danger {
    color: var(--hm-danger);
    font-weight: 500;
  }
  .sep {
    height: 1px;
    margin: 4px 6px;
    background: var(--hm-line);
  }
</style>
