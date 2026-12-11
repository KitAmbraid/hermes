<script lang="ts">
  import type { Fraction, TrackerView } from "../types";

  let {
    view,
    onCellClick,
    selected = null,
  }: {
    view: TrackerView;
    onCellClick: (stageId: string, variantId: string) => void;
    selected?: { stageId: string; variantId: string } | null;
  } = $props();

  function cellState({ done, total }: Fraction): string {
    if (total === 0) return "empty";
    if (done >= total) return "done";
    if (done > 0) return "progress";
    return "todo";
  }

  function percent({ done, total }: Fraction): number {
    return total === 0 ? 0 : Math.min(100, Math.round((done / total) * 100));
  }
</script>

<div class="grid-card">
  <table class="tracker-grid">
    <thead>
      <tr>
        <th class="corner"></th>
        {#each view.variants as variant (variant.id)}
          <th scope="col">{variant.label}</th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each view.stages as stage (stage.id)}
        <tr class:locked={stage.locked}>
          <th scope="row"
            >{#if stage.locked}<svg
                class="lock"
                aria-hidden="true"
                width="12"
                height="12"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2.2"
                stroke-linecap="round"
                stroke-linejoin="round"
                ><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V7a4 4 0 0 1 8 0v4" /></svg
              >{/if}{stage.label}</th
          >
          {#each stage.perVariant as cell (cell.variantId)}
            {@const isSelected =
              selected?.stageId === stage.id && selected?.variantId === cell.variantId}
            <td>
              <button
                type="button"
                class="chip {stage.locked ? 'locked' : cellState(cell.progress)}"
                class:selected={isSelected}
                aria-pressed={isSelected}
                disabled={stage.locked}
                onclick={() => onCellClick(stage.id, cell.variantId)}
                >{cell.progress.done}/{cell.progress.total}<span class="bar" aria-hidden="true"
                  ><span style:width="{percent(cell.progress)}%"></span></span
                ></button
              >
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .grid-card {
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
    border-radius: var(--hm-radius-lg);
    overflow-x: auto;
  }

  .tracker-grid {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    border-bottom: 1px solid var(--hm-line);
  }
  tbody tr:last-child > * {
    border-bottom: 0;
  }

  thead th {
    padding: 14px 6px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--hm-text-muted);
    text-align: center;
  }
  thead th.corner {
    width: 15%;
  }

  tbody th {
    padding: 0 16px;
    text-align: left;
    white-space: nowrap;
    font-weight: 600;
    color: var(--hm-text);
  }
  tr.locked th {
    color: var(--hm-text-dim);
  }
  .lock {
    margin-right: 8px;
    vertical-align: -1px;
  }

  td {
    padding: 8px 6px;
    text-align: center;
  }

  .chip {
    width: 100%;
    max-width: 92px;
    min-height: 44px;
    padding: 7px 10px 8px;
    flex-direction: column;
    align-items: stretch;
    justify-content: center;
    gap: 6px;
    font-weight: 600;
    line-height: 1;
  }
  .bar {
    display: block;
    height: 3px;
    border-radius: 2px;
    background: var(--hm-line-chip);
    overflow: hidden;
  }
  .bar > span {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--hm-accent);
  }

  .chip.progress {
    border-color: color-mix(in srgb, var(--hm-accent) 45%, var(--hm-line-chip));
  }
  .chip.done {
    background: color-mix(in srgb, var(--hm-accent) 16%, var(--hm-surface));
    border-color: color-mix(in srgb, var(--hm-accent) 60%, var(--hm-surface));
  }
  .chip.empty {
    background: transparent;
    border-style: dashed;
  }
  .chip.locked,
  .chip.locked:disabled {
    opacity: 1;
    background: transparent;
    border-color: #1f242d;
    color: var(--hm-text-faint);
  }
  .chip.empty .bar,
  .chip.locked .bar {
    visibility: hidden;
  }
  .chip.selected {
    box-shadow:
      0 0 0 2px var(--hm-accent),
      0 0 0 6px color-mix(in srgb, var(--hm-accent) 18%, transparent);
  }
</style>
