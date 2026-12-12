<script lang="ts">
  import type { AddPreview } from "../types";
  import DialogShell from "./DialogShell.svelte";

  let {
    preview,
    busy,
    staleNote,
    onConfirm,
    onCancel,
    onChangeFile,
  }: {
    preview: Extract<AddPreview, { status: "new" }>;
    busy: boolean;
    staleNote: boolean;
    onConfirm: () => void;
    onCancel: () => void;
    onChangeFile: () => void;
  } = $props();

  const pack = $derived(preview.pack);
  const kb = $derived((preview.file.sizeBytes / 1024).toFixed(1));
</script>

<DialogShell labelledBy="add-review-title" onClose={onCancel}>
  <div class="head">
    <span class="kicker">Add pack</span>
    <h2 id="add-review-title">Install {pack.name}?</h2>
  </div>

  {#if staleNote}
    <p class="stale" role="status">The folder changed while this was open, so the details below were refreshed.</p>
  {/if}

  <div class="file">
    <div class="initial" aria-hidden="true">{pack.name.charAt(0).toUpperCase()}</div>
    <div class="info">
      <span class="title">{pack.name} · v{pack.version}</span>
      <span class="mono">{preview.file.fileName} · {kb} KB · from {preview.file.folder}</span>
    </div>
    <button type="button" class="change" onclick={onChangeFile}>Change file</button>
  </div>

  <dl>
    <dt>Game</dt>
    <dd>{pack.game}</dd>
    <dt>Pack id</dt>
    <dd class="code">{pack.id}</dd>
    <dt>Stages</dt>
    <dd>{pack.stageNames.join(", ")}</dd>
    <dt>Variants</dt>
    <dd class="chips">
      {#each pack.variantIds as v (v)}<span class="chip">{v}</span>{/each}
    </dd>
  </dl>

  <ul class="checks">
    <li><span aria-hidden="true">✓</span>The file reads as a valid Hermes pack</li>
    <li><span aria-hidden="true">✓</span>No pack with the id {pack.id} is installed</li>
    <li><span aria-hidden="true">✓</span>Every stage it depends on exists in the pack</li>
    {#if preview.trackersWaiting > 0}
      <li><span aria-hidden="true">✓</span>{preview.trackersWaiting} trackers will use this pack again</li>
    {/if}
  </ul>
  {#if preview.lookalike}
    <p class="note">{preview.lookalike} in your packs folder also looks like this pack and couldn't load</p>
  {/if}
  <p class="note">
    Hermes copies the file into your packs folder, so moving or deleting the original later is fine.
  </p>

  {#snippet footer()}
    <button type="button" onclick={onCancel}>Cancel</button>
    <button type="button" class="primary" disabled={busy} onclick={onConfirm}>Install pack</button>
  {/snippet}
</DialogShell>

<style>
  .head {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .stale {
    margin: 0;
    padding: 8px 12px;
    border-radius: var(--hm-radius-sm);
    background: var(--hm-raised);
    color: var(--hm-text-muted);
    font-size: 13px;
  }
  .file {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    border-radius: 12px;
  }
  .initial {
    width: 44px;
    height: 44px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 11px;
    color: var(--hm-accent);
    background: color-mix(in srgb, var(--hm-accent) 14%, var(--hm-surface));
    border: 1px solid color-mix(in srgb, var(--hm-accent) 40%, var(--hm-line));
    font: 700 17px var(--hm-font-display);
  }
  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .title {
    font-weight: 600;
    font-size: 15px;
  }
  .info .mono {
    overflow-wrap: anywhere;
  }
  .change {
    all: unset;
    cursor: pointer;
    min-height: 36px;
    padding: 0 12px;
    display: inline-flex;
    align-items: center;
    border-radius: var(--hm-radius-sm);
    border: 1px solid var(--hm-line-strong);
    font-size: 13px;
    font-weight: 500;
  }
  .change:hover {
    background: var(--hm-raised-hover);
  }
  dl {
    margin: 0;
    display: grid;
    grid-template-columns: 120px minmax(0, 1fr);
    gap: 10px 16px;
  }
  dt {
    color: var(--hm-text-muted);
  }
  dd {
    margin: 0;
    line-height: 1.5;
  }
  .code {
    font: 13px ui-monospace, "JetBrains Mono", monospace;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    font-size: 12px;
    font-weight: 600;
  }
  .checks {
    list-style: none;
    margin: 0;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: 13px;
    background: color-mix(in srgb, var(--hm-accent) 7%, var(--hm-surface));
    border: 1px solid color-mix(in srgb, var(--hm-accent) 28%, var(--hm-line));
    border-radius: 12px;
  }
  .checks li {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .checks span {
    color: var(--hm-accent);
    font-weight: 700;
  }
</style>
