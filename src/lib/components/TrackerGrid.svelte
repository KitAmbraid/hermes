<script lang="ts">
  import type { TrackerView } from "../types";

  let {
    view,
    onCellClick,
  }: {
    view: TrackerView;
    onCellClick: (stageId: string, variantId: string) => void;
  } = $props();
</script>

<table class="tracker-grid">
  <thead>
    <tr>
      <th></th>
      {#each view.variants as variant (variant.id)}
        <th>{variant.label}</th>
      {/each}
    </tr>
  </thead>
  <tbody>
    {#each view.stages as stage (stage.id)}
      <tr class:locked={stage.locked}>
        <th>{stage.label}</th>
        {#each stage.perVariant as cell (cell.variantId)}
          <td>
            <button
              type="button"
              disabled={stage.locked}
              onclick={() => onCellClick(stage.id, cell.variantId)}
            >
              {cell.progress.done}/{cell.progress.total}
            </button>
          </td>
        {/each}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .tracker-grid {
    border-collapse: collapse;
    width: 100%;
  }
  .tracker-grid th,
  .tracker-grid td {
    border: 1px solid #ccc;
    padding: 0.5rem;
    text-align: center;
  }
  tr.locked {
    opacity: 0.5;
  }
</style>
