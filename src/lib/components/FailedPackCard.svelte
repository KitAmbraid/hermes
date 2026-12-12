<script lang="ts">
  import type { PackEntry } from "../types";
  import ProblemList from "./ProblemList.svelte";

  let {
    entry,
    onReload,
    onReveal,
    onRemove,
  }: {
    entry: Extract<PackEntry, { status: "failed" }>;
    onReload: () => void;
    onReveal: () => void;
    onRemove: () => void;
  } = $props();

  let showAll = $state(false);

  let first = $derived(entry.problems[0]);
  let summary = $derived.by(() => {
    if (!first) return "Fix the file and press Reload, or remove it.";
    const where = first.line > 0 ? `Line ${first.line}, column ${first.column}: ` : "";
    return `${where}${first.message}. Fix the file and press Reload, or remove it.`;
  });
</script>

<li class="card">
  <div class="icon" aria-hidden="true">
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
      ><path d="M12 9v4M12 17h.01M10.3 3.9 2.4 18a2 2 0 0 0 1.7 3h15.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z" /></svg
    >
  </div>
  <div class="body">
    <div class="title">
      <span class="file">{entry.fileName}</span>
      <span class="status">Couldn't load</span>
    </div>
    <span class="summary">{summary}</span>
    {#if entry.problems.length > 1}
      <button type="button" class="toggle" aria-expanded={showAll} onclick={() => (showAll = !showAll)}
        >Show all {entry.problems.length} problems</button
      >
      {#if showAll}
        <ProblemList problems={entry.problems} />
      {/if}
    {/if}
  </div>
  <div class="actions">
    <button type="button" class="btn" onclick={onReload}>Reload</button>
    <button type="button" class="btn" onclick={onReveal}>Show in folder</button>
    <button type="button" class="btn danger" onclick={onRemove}>Remove file</button>
  </div>
</li>

<style>
  .card {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 18px;
    padding: 18px 18px 18px 20px;
    background: var(--hm-surface);
    border: 1px dashed var(--hm-line-strong);
    border-radius: var(--hm-radius-lg);
  }
  .icon {
    width: 48px;
    height: 48px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 12px;
    color: var(--hm-danger);
    background: color-mix(in srgb, var(--hm-danger) 8%, var(--hm-surface));
    border: 1px solid color-mix(in srgb, var(--hm-danger) 35%, var(--hm-line));
  }
  .body {
    flex: 1 1 320px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
  }
  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .file {
    font: 500 15px/1.3 ui-monospace, "JetBrains Mono", monospace;
  }
  .status {
    font-size: 12px;
    font-weight: 600;
    color: var(--hm-danger);
  }
  .summary {
    color: var(--hm-text-muted);
    font-size: 13px;
    line-height: 1.45;
  }
  .toggle {
    all: unset;
    cursor: pointer;
    color: var(--hm-accent);
    font-size: 13px;
    font-weight: 500;
  }
  .body :global(.problems) {
    align-self: stretch;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .btn {
    all: unset;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    min-height: 36px;
    padding: 0 12px;
    border-radius: var(--hm-radius-sm);
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    font-size: 13px;
    font-weight: 500;
  }
  .btn:hover {
    background: var(--hm-raised-hover);
  }
  .btn.danger {
    background: none;
    border-color: transparent;
    color: var(--hm-danger);
  }
</style>
