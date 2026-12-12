<script lang="ts">
  import type { AddPreview, PackDetails } from "../types";
  import ChangeSummary from "./ChangeSummary.svelte";
  import DialogShell from "./DialogShell.svelte";

  let {
    preview,
    busy,
    staleNote,
    onConfirm,
    onCancel,
  }: {
    preview: Extract<AddPreview, { status: "update" }>;
    busy: boolean;
    staleNote: boolean;
    onConfirm: () => void;
    onCancel: () => void;
  } = $props();

  const incoming = $derived(preview.incoming);
  const installed = $derived(preview.installed);
  const counts = (p: PackDetails) => `${p.stageNames.length} stages · ${p.variantIds.length} variants`;
</script>

<DialogShell labelledBy="update-pack-title" width={640} onClose={onCancel}>
  <div class="head">
    <span class="kicker">Add pack · already installed</span>
    <h2 id="update-pack-title">Update {incoming.name} to v{incoming.version}?</h2>
    <p class="lead">
      This file has the same pack id as one you have, so it replaces it.{#if preview.trackerCount > 0}
        Your {preview.trackerCount} trackers switch to v{incoming.version} and keep their progress.{/if}
    </p>
    {#if preview.versionNotNewer}
      <p class="lead warn">
        This file's version (v{incoming.version}) isn't newer than the installed one (v{installed.version}).
      </p>
    {/if}
    {#if staleNote}
      <p class="lead" role="status">The folder changed while this was open, so the details below were refreshed.</p>
    {/if}
  </div>

  <div class="compare">
    <div class="box">
      <span class="label">Installed</span>
      <span class="ver">v{installed.version}</span>
      <span class="counts">{counts(installed)}</span>
    </div>
    <span class="arrow" aria-hidden="true">→</span>
    <div class="box next">
      <span class="label">This file</span>
      <span class="ver">v{incoming.version}</span>
      <span class="counts">{counts(incoming)}</span>
    </div>
  </div>

  <ChangeSummary diff={preview.diff} />

  {#if preview.lookalike}
    <p class="note">{preview.lookalike} in your packs folder also looks like this pack and couldn't load</p>
  {/if}

  {#snippet footer()}
    <button type="button" onclick={onCancel}>Cancel</button>
    <button type="button" class="primary" disabled={busy} onclick={onConfirm}>
      Update to v{incoming.version}
    </button>
  {/snippet}
</DialogShell>

<style>
  .head {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .warn {
    color: var(--hm-danger);
  }
  .compare {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 32px minmax(0, 1fr);
    align-items: center;
    gap: 8px;
  }
  .box {
    padding: 14px;
    border-radius: 12px;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .box.next {
    background: color-mix(in srgb, var(--hm-accent) 8%, var(--hm-raised));
    border-color: color-mix(in srgb, var(--hm-accent) 45%, var(--hm-line));
  }
  .label {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--hm-text-muted);
  }
  .next .label {
    color: var(--hm-accent);
  }
  .ver {
    font: 600 20px var(--hm-font-display);
  }
  .counts {
    font-size: 13px;
    color: var(--hm-text-muted);
  }
  .arrow {
    text-align: center;
    color: var(--hm-text-dim);
    font-size: 20px;
  }
</style>
