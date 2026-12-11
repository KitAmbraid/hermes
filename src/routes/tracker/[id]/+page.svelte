<script lang="ts">
  import { page } from "$app/stores";
  import { onMount } from "svelte";
  import { createTrackerStore } from "$lib/trackerStore.svelte";
  import TrackerGrid from "$lib/components/TrackerGrid.svelte";
  import StageDetailPanel from "$lib/components/StageDetailPanel.svelte";
  import type { ObjectiveView } from "$lib/types";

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

  function onChange(objective: ObjectiveView, value: number) {
    if (!selected) return;
    store.update(selected.variantId, selected.stageId, objective.groupId, objective.id, value);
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
    <TrackerGrid view={store.view} {onCellClick} {selected} />
  {/if}

  {#if activeStage && activeCell && selected}
    <StageDetailPanel
      stageLabel={activeStage.label}
      variantLabel={selected.variantId}
      objectives={activeCell.objectives}
      materials={activeStage.materials}
      progress={activeCell.progress}
      {onChange}
      onClose={closePanel}
    />
  {/if}
</main>

<style>
  main {
    min-height: 100vh;
    padding: 24px 28px 40px;
    display: flex;
    flex-direction: column;
    gap: 20px;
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
