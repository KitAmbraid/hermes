<script lang="ts">
  import type { PackEntry, TrackerSummary } from "../types";
  import { removeFailedFile, removePack } from "../api";
  import DialogShell from "./DialogShell.svelte";

  let {
    entry,
    trackers,
    onDone,
    onCancel,
  }: {
    entry: PackEntry;
    /** Trackers built from this pack. Empty for a failed file. */
    trackers: TrackerSummary[];
    onDone: () => void;
    onCancel: () => void;
  } = $props();

  let deleteTrackers = $state(false);
  let needsPermanent = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  const title = $derived(entry.status === "loaded" ? entry.name : entry.fileName);
  const count = $derived(trackers.length);

  async function submit() {
    if (busy) return;
    busy = true;
    error = null;
    try {
      if (entry.status === "loaded") {
        await removePack(entry.id, deleteTrackers, needsPermanent);
      } else {
        await removeFailedFile(entry.fileName, needsPermanent);
      }
      onDone();
    } catch (e) {
      if (e === "trash_unavailable") needsPermanent = true;
      else error = typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<DialogShell labelledBy="remove-title" role="alertdialog" width={560} onClose={onCancel}>
  <h2 id="remove-title">Remove {title}?</h2>

  {#if needsPermanent}
    <p class="lead">Hermes couldn't move the file to the trash. Delete it permanently instead?</p>
  {:else if count === 0}
    <p class="lead">The file moves to your system trash.</p>
  {:else}
    <p class="lead">{count} trackers are built from this pack. Choose what happens to them.</p>
    <ul class="trackers">
      {#each trackers as t (t.id)}
        <li>
          <span>{t.name}</span>
          <span class="meta">{t.variantCount} variants · {t.percentDone ?? 0}% done</span>
        </li>
      {/each}
    </ul>
    <label class="choice" class:selected={!deleteTrackers}>
      <input type="radio" name="remove-trackers" checked={!deleteTrackers} onchange={() => (deleteTrackers = false)} />
      <span>
        <strong>Keep the trackers and their progress</strong>
        <span class="meta">They show as "pack missing" until you add the pack again, then pick up where you left off.</span>
      </span>
    </label>
    <label class="choice danger" class:selected={deleteTrackers}>
      <input type="radio" name="remove-trackers" checked={deleteTrackers} onchange={() => (deleteTrackers = true)} />
      <span>
        <strong>Delete the {count} trackers too</strong>
        <span class="meta">Their progress is gone for good. This can't be undone.</span>
      </span>
    </label>
    <p class="note">The file moves to your system trash, so the pack itself can be restored from there.</p>
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#snippet footer()}
    <button type="button" onclick={onCancel}>Cancel</button>
    <button type="button" class="danger" disabled={busy} onclick={submit}>
      {needsPermanent
        ? "Delete permanently"
        : count > 0 && deleteTrackers
          ? `Remove pack and ${count} trackers`
          : "Remove pack"}
    </button>
  {/snippet}
</DialogShell>

<style>
  .trackers {
    list-style: none;
    margin: 0;
    padding: 0;
    border: 1px solid var(--hm-line);
    border-radius: 12px;
    max-height: 180px;
    overflow-y: auto;
  }
  .trackers li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 14px;
  }
  .trackers li + li {
    border-top: 1px solid var(--hm-line);
  }
  .meta {
    display: block;
    font-size: 13px;
    color: var(--hm-text-muted);
  }
  .trackers .meta {
    display: inline;
  }
  .choice {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px 14px;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    border-radius: 12px;
    cursor: pointer;
  }
  .choice input {
    margin-top: 3px;
    accent-color: var(--hm-accent);
  }
  /* The selected card shows focus and selection together (arrow keys move both),
     so the radio's own focus ring isn't needed. */
  .choice input:focus-visible {
    outline: none;
  }
  .choice.selected {
    background: color-mix(in srgb, var(--hm-accent) 8%, var(--hm-raised));
    border-color: color-mix(in srgb, var(--hm-accent) 50%, var(--hm-line));
  }
  .choice.danger.selected {
    background: color-mix(in srgb, var(--hm-danger) 8%, var(--hm-raised));
    border-color: color-mix(in srgb, var(--hm-danger) 50%, var(--hm-line));
  }
  .choice.danger input {
    accent-color: var(--hm-danger);
  }
  .error {
    margin: 0;
    color: var(--hm-danger);
  }
</style>
