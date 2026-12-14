<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { choosePackFile, listPackEntries, listTrackers, openPacksDir, revealPackFile } from "$lib/api";
  import { createPackFlow } from "$lib/packFlow.svelte";
  import type { PackEntry, PackLibrary, TrackerSummary } from "$lib/types";
  import PackCard from "$lib/components/PackCard.svelte";
  import FailedPackCard from "$lib/components/FailedPackCard.svelte";
  import DropZone from "$lib/components/DropZone.svelte";
  import AddErrorDialog from "$lib/components/AddErrorDialog.svelte";
  import AddReviewDialog from "$lib/components/AddReviewDialog.svelte";
  import UpdatePackDialog from "$lib/components/UpdatePackDialog.svelte";
  import ReloadDialog from "$lib/components/ReloadDialog.svelte";
  import RemovePackDialog from "$lib/components/RemovePackDialog.svelte";

  let library = $state<PackLibrary>({ dir: "", entries: [] });
  let loadError = $state<string | null>(null);

  async function refresh() {
    try {
      library = await listPackEntries();
      loadError = null;
    } catch (e) {
      loadError = typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
    }
  }

  const flow = createPackFlow(refresh);

  let removing = $state<{ entry: PackEntry; trackers: TrackerSummary[] } | null>(null);

  async function startRemove(entry: PackEntry) {
    try {
      const trackers =
        entry.status === "loaded" ? (await listTrackers()).filter((t) => t.packId === entry.id) : [];
      removing = { entry, trackers };
    } catch (e) {
      loadError = typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
    }
  }

  function removeDone() {
    removing = null;
    refresh();
  }

  async function chooseAnotherFile() {
    await flow.cancel();
    await addFromPicker();
  }

  async function addFromPicker() {
    if (flow.busy) return;
    const path = await choosePackFile();
    if (path) await flow.add(path);
  }

  onMount(() => {
    refresh();
    if (page.url.searchParams.get("add") === "1") addFromPicker();

    let unlisten: (() => void) | undefined;
    let destroyed = false;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        if (e.payload.type !== "drop" || flow.busy) return;
        const path = e.payload.paths[0];
        if (path) flow.add(path);
      })
      .then((fn) => {
        if (destroyed) fn();
        else unlisten = fn;
      });
    return () => {
      destroyed = true;
      unlisten?.();
    };
  });
</script>

<main>
  <div class="top">
    <div class="titles">
      <span class="eyebrow">Library · {library.entries.length} {library.entries.length === 1 ? "file" : "files"}</span>
      <h1>Packs</h1>
      <p class="lead">
        A pack describes what a tracker follows: its stages, steps and variants. Every tracker is built from one pack.
      </p>
    </div>
    <div class="actions">
      <button type="button" class="btn" onclick={() => openPacksDir()}>Open packs folder</button>
      <button type="button" class="btn" disabled={flow.busy} onclick={() => flow.reload()}>Reload</button>
      <button type="button" class="btn primary" disabled={flow.busy} onclick={addFromPicker}>Add pack</button>
    </div>
  </div>

  {#if flow.notice}
    <div class="notice" role="status">
      <span>{flow.notice}</span>
      <button type="button" class="dismiss" aria-label="Dismiss" onclick={() => flow.dismissNotice()}>×</button>
    </div>
  {/if}
  {#if loadError}
    <div class="notice" role="alert"><span>{loadError}</span></div>
  {/if}

  {#if library.entries.length === 0}
    <p class="empty">No packs yet. Add one to start a tracker.</p>
  {:else}
    <ul class="list">
      {#each library.entries as entry (entry.fileName)}
        {#if entry.status === "loaded"}
          <PackCard {entry} onRemove={() => startRemove(entry)} onUpdate={addFromPicker} onReveal={() => revealPackFile(entry.fileName)} />
        {:else}
          <FailedPackCard
            {entry}
            onReload={() => flow.reload()}
            onReveal={() => revealPackFile(entry.fileName)}
            onRemove={() => startRemove(entry)}
          />
        {/if}
      {/each}
    </ul>
  {/if}

  <DropZone onChoose={addFromPicker} disabled={flow.busy} />

  {#if flow.dialog?.kind === "error"}
    <AddErrorDialog
      fileName={flow.dialog.fileName}
      problems={flow.dialog.problems}
      onClose={() => flow.cancel()}
      onChooseAnother={chooseAnotherFile}
    />
  {:else if flow.dialog?.kind === "review"}
    <AddReviewDialog
      preview={flow.dialog.preview}
      busy={flow.busy}
      staleNote={flow.staleNote}
      onConfirm={() => flow.confirm()}
      onCancel={() => flow.cancel()}
      onChangeFile={chooseAnotherFile}
    />
  {:else if flow.dialog?.kind === "update"}
    <UpdatePackDialog
      preview={flow.dialog.preview}
      busy={flow.busy}
      staleNote={flow.staleNote}
      onConfirm={() => flow.confirm()}
      onCancel={() => flow.cancel()}
    />
  {:else if flow.dialog?.kind === "reload"}
    <ReloadDialog
      changes={flow.dialog.changes}
      busy={flow.busy}
      staleNote={flow.staleNote}
      onConfirm={() => flow.confirm()}
      onCancel={() => flow.cancel()}
    />
  {/if}

  {#if removing}
    <RemovePackDialog
      entry={removing.entry}
      trackers={removing.trackers}
      onDone={removeDone}
      onCancel={() => (removing = null)}
    />
  {/if}

  <p class="footer">
    Packs live in <code>{library.dir}</code> · files changed there show up after Reload.
  </p>
</main>

<style>
  main {
    max-width: 1040px;
    margin: 0 auto;
    padding: 36px 28px 48px;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }
  .titles {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .eyebrow {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--hm-text-muted);
  }
  h1 {
    font-size: 32px;
    line-height: 1.1;
  }
  .lead {
    margin: 0;
    max-width: 560px;
    color: var(--hm-text-muted);
    line-height: 1.5;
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
    min-height: 40px;
    padding: 0 14px;
    border-radius: var(--hm-radius);
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    font-weight: 500;
  }
  .btn:hover:not(:disabled) {
    background: var(--hm-raised-hover);
  }
  .btn:disabled {
    cursor: default;
    opacity: 0.5;
  }
  .btn.primary {
    padding: 0 16px;
    background: var(--hm-accent);
    border-color: var(--hm-accent);
    color: var(--hm-on-accent);
    font-weight: 600;
  }
  .btn.primary:hover:not(:disabled) {
    background: var(--hm-accent-hover);
    border-color: var(--hm-accent-hover);
  }
  .notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 14px;
    border-radius: var(--hm-radius);
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
  }
  .dismiss {
    all: unset;
    cursor: pointer;
    padding: 0 6px;
    color: var(--hm-text-muted);
    font-size: 18px;
    line-height: 1;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .empty {
    margin: 0;
    color: var(--hm-text-muted);
  }
  .footer {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    color: var(--hm-text-dim);
    font-size: 13px;
  }
  code {
    font: 12px/1.4 ui-monospace, "JetBrains Mono", monospace;
    color: var(--hm-text-muted);
    padding: 2px 6px;
    background: var(--hm-surface);
    border-radius: 6px;
  }
</style>
