<script lang="ts">
  import type { PackChange } from "../types";
  import ChangeSummary from "./ChangeSummary.svelte";
  import ProblemList from "./ProblemList.svelte";
  import DialogShell from "./DialogShell.svelte";
  import StaleNote from "./StaleNote.svelte";

  let {
    changes,
    busy,
    staleNote,
    onConfirm,
    onCancel,
  }: {
    changes: PackChange[];
    busy: boolean;
    staleNote: boolean;
    onConfirm: () => void;
    onCancel: () => void;
  } = $props();

  const needing = $derived(changes.filter((c) => c.needsConfirm));
  const others = $derived(changes.filter((c) => !c.needsConfirm));

  function otherLine(c: PackChange): string {
    switch (c.kind) {
      case "new":
        return `${c.name}: new pack`;
      case "back":
        return `${c.name}: back, ${c.trackerCount} trackers use it again`;
      case "changed":
        return `${c.name}: updated`;
      default:
        return `${c.name}: couldn't load`;
    }
  }
</script>

<DialogShell labelledBy="reload-title" width={640} onClose={onCancel}>
  <h2 id="reload-title">Apply changes from the packs folder?</h2>
  {#if staleNote}
    <StaleNote />
  {/if}

  {#each needing as c (`${c.kind}:${c.packId}:${c.fileName}`)}
    <section class="change">
      <div class="name">
        <strong>{c.name}</strong>
        <span class="mono">{c.fileName}</span>
      </div>
      {#if c.kind === "changed"}
        {#if c.diff}<ChangeSummary diff={c.diff} />{/if}
      {:else if c.kind === "gone"}
        <p class="lead">The file is gone. {c.trackerCount} trackers will show "pack missing".</p>
      {:else if c.kind === "broken"}
        <p class="lead">
          It no longer loads. {c.trackerCount} trackers will show "pack missing" until it's fixed.
        </p>
        <ProblemList problems={c.problems} />
      {/if}
    </section>
  {/each}

  {#if others.length > 0}
    <div class="also">
      <span class="kicker">Also in this reload:</span>
      <ul>
        {#each others as c (`${c.kind}:${c.packId}:${c.fileName}`)}<li>{otherLine(c)}</li>{/each}
      </ul>
    </div>
  {/if}

  {#snippet footer()}
    <button type="button" onclick={onCancel}>Cancel</button>
    <button type="button" class="primary" disabled={busy} onclick={onConfirm}>Apply</button>
  {/snippet}
</DialogShell>

<style>
  .change {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    border-radius: 12px;
  }
  .name {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 10px;
  }
  .also {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .also ul {
    margin: 0;
    padding-left: 18px;
    color: var(--hm-text-muted);
    font-size: 13px;
  }
</style>
