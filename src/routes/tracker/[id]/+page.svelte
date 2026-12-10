<script lang="ts">
  import { page } from "$app/stores";
  import { onMount } from "svelte";
  import { createTrackerStore } from "$lib/trackerStore.svelte";
  import TrackerGrid from "$lib/components/TrackerGrid.svelte";
  import StageDetailPanel from "$lib/components/StageDetailPanel.svelte";

  const trackerId = $page.params.id as string;
  const store = createTrackerStore(trackerId);

  let selected = $state<{ stageId: string; variantId: string } | null>(null);

  onMount(() => store.load());

  function onCellClick(stageId: string, variantId: string) {
    selected = { stageId, variantId };
  }

  function closePanel() {
    selected = null;
  }

  function onChange(objectiveId: string, value: number) {
    if (!selected || !activeCell) return;
    const objective = activeCell.objectives.find((o) => o.id === objectiveId);
    if (!objective) return;
    store.update(selected.variantId, selected.stageId, objective.groupId, objectiveId, value);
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

  {#if store.view}
    <TrackerGrid view={store.view} {onCellClick} />
  {/if}

  {#if activeStage && activeCell && selected}
    <StageDetailPanel
      stageLabel={activeStage.label}
      variantLabel={selected.variantId}
      objectives={activeCell.objectives}
      {onChange}
      onClose={closePanel}
    />
  {/if}
</main>

<style>
  .error {
    color: #b00020;
  }
</style>
