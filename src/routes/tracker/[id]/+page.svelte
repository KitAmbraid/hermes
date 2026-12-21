<script lang="ts">
  import { page } from "$app/stores";
  import { onMount } from "svelte";
  import { listPackEntries, listTrackers } from "$lib/api";
  import { bannerLink, missingPackBanners, type MissingBanner } from "$lib/missingPacks";
  import { header } from "$lib/header.svelte";
  import { createTrackerStore } from "$lib/trackerStore.svelte";
  import TrackerGrid from "$lib/components/TrackerGrid.svelte";
  import KanbanBoard from "$lib/components/KanbanBoard.svelte";
  import StageDetailPanel from "$lib/components/StageDetailPanel.svelte";
  import type { ObjectiveView } from "$lib/types";

  const trackerId = $page.params.id as string;
  const store = createTrackerStore(trackerId);

  // Same action as the Trackers page banner for this pack.
  let missing = $state<MissingBanner | null>(null);
  let selected = $state<{ stageId: string; variantId: string } | null>(null);

  onMount(() => {
    Promise.all([listTrackers(), listPackEntries()])
      .then(([trackers, library]) => {
        const summary = trackers.find((t) => t.id === trackerId);
        header.title = summary?.name ?? null;
        if (summary?.packMissing) {
          missing =
            missingPackBanners(trackers, library.entries).find((b) => b.packId === summary.packId) ?? null;
        } else store.load();
      })
      .catch(() => store.load());
    return () => {
      header.title = null;
    };
  });

  // The app header shows this tracker's legend and overall progress.
  $effect(() => {
    header.view = store.view;
    return () => {
      header.view = null;
    };
  });

  function onCellClick(stageId: string, variantId: string) {
    selected = { stageId, variantId };
  }

  // A kanban tracker has one internal variant; a card stands for that cell.
  function onCardClick(stageId: string) {
    const variantId = store.view?.stages.find((s) => s.id === stageId)?.perVariant[0]?.variantId;
    if (variantId) selected = { stageId, variantId };
  }

  function onNoteChange(stageId: string) {
    return (text: string) => store.setNote(stageId, text);
  }

  function closePanel() {
    selected = null;
  }

  function onChange(objective: ObjectiveView, value: number) {
    if (!selected) return;
    store.update(selected.variantId, selected.stageId, objective.groupId, objective.id, value);
  }

  function onCompleteAll() {
    if (!selected) return;
    store.completeStage(selected.variantId, selected.stageId);
  }

  function onCompleteGroup(groupId: string) {
    if (!selected) return;
    store.completeStage(selected.variantId, selected.stageId, groupId);
  }

  function onGroupToggle(groupId: string, open: boolean) {
    if (!selected) return;
    store.setGroupOpen(selected.variantId, selected.stageId, groupId, open);
  }

  let activeStage = $derived.by(() => {
    if (!selected || !store.view) return null;
    const sel = selected;
    return store.view.stages.find((s) => s.id === sel.stageId) ?? null;
  });
  let activeCell = $derived.by(() => {
    if (!activeStage || !selected) return null;
    const sel = selected;
    return activeStage.perVariant.find((p) => p.variantId === sel.variantId) ?? null;
  });
</script>

<main>
  {#if store.error}
    <p class="error">{store.error}</p>
  {/if}

  {#if missing}
    {@const link = bannerLink(missing.action)}
    <div class="missing" role="status">
      <p>This tracker's pack ({missing.packId}) is missing. Its progress is saved.</p>
      <a class="go" href={link.href}>{link.label}</a>
    </div>
  {/if}

  {#if store.view?.packType === "kanban"}
    <KanbanBoard view={store.view} selectedStageId={selected?.stageId ?? null} {onCardClick} />
  {:else if store.view}
    <TrackerGrid view={store.view} {onCellClick} onReorder={store.reorder} {selected} />
  {/if}

  {#if activeStage && activeCell && selected && store.view}
    {#if store.view.packType === "kanban"}
      {#key activeStage.id}
        <StageDetailPanel
          stageLabel={activeStage.label}
          variantLabel=""
          objectives={activeCell.objectives}
          materials={activeStage.materials}
          progress={activeCell.progress}
          readOnly={activeCell.locked}
          note={store.view.notes[activeStage.id] ?? ""}
          onNoteChange={onNoteChange(activeStage.id)}
          openGroups={activeCell.openGroups}
          {onChange}
          {onCompleteAll}
          {onCompleteGroup}
          {onGroupToggle}
          onClose={closePanel}
        />
      {/key}
    {:else}
      <StageDetailPanel
        stageLabel={activeStage.label}
        variantLabel={selected.variantId}
        objectives={activeCell.objectives}
        materials={activeStage.materials}
        progress={activeCell.progress}
        openGroups={activeCell.openGroups}
        {onChange}
        {onCompleteAll}
        {onCompleteGroup}
        {onGroupToggle}
        onClose={closePanel}
      />
    {/if}
  {/if}
</main>

<style>
  main {
    padding: 20px 28px 40px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .missing {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
  }
  .missing p {
    margin: 0;
    color: var(--hm-text-muted);
  }
  .go {
    display: inline-flex;
    align-items: center;
    min-height: 40px;
    padding: 0 14px;
    border-radius: var(--hm-radius);
    background: var(--hm-accent);
    color: var(--hm-on-accent);
    font-weight: 600;
    text-decoration: none;
  }
  .error {
    margin: 0;
    padding: 12px 16px;
    border-radius: var(--hm-radius);
    background: color-mix(in srgb, var(--hm-danger) 12%, var(--hm-surface));
    border: 1px solid color-mix(in srgb, var(--hm-danger) 40%, var(--hm-surface));
    color: var(--hm-danger);
  }
</style>
