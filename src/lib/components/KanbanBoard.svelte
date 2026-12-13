<script lang="ts">
  import { BOARD_COLUMNS, groupStages } from "../boardColumns";
  import type { Fraction, TrackerView } from "../types";

  let {
    view,
    selectedStageId,
    onCardClick,
  }: {
    view: TrackerView;
    selectedStageId: string | null;
    onCardClick: (stageId: string) => void;
  } = $props();

  let groups = $derived(groupStages(view));

  function percent({ done, total }: Fraction): number {
    return total === 0 ? 0 : Math.min(100, Math.round((done / total) * 100));
  }

  function firstLine(text: string | undefined): string | null {
    const line = text?.split("\n").find((l) => l.trim() !== "");
    return line?.trim() ?? null;
  }
</script>

<div class="board">
  {#each BOARD_COLUMNS as column (column.id)}
    {@const stages = groups[column.id]}
    <section class="column {column.id}" aria-labelledby="col-{column.id}">
      <h3 id="col-{column.id}">{column.label} <span class="count">({stages.length})</span></h3>
      <div class="cards">
        {#each stages as stage (stage.id)}
          {@const cell = stage.perVariant[0]}
          {@const note = firstLine(view.notes[stage.id])}
          {@const isSelected = selectedStageId === stage.id}
          <button
            type="button"
            class="card {column.id}"
            class:selected={isSelected}
            aria-pressed={isSelected}
            data-stage={stage.id}
            onclick={() => onCardClick(stage.id)}
          >
            <span class="name">
              {#if cell.locked}<svg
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
                >{/if}{stage.label}
            </span>
            {#if cell.locked && cell.missing.length > 0}
              <span class="needs">Needs: {cell.missing.join(", ")}</span>
            {/if}
            {#if cell.progress.total > 0}
              <span class="progress">
                <span class="bar" aria-hidden="true"><span style:width="{percent(cell.progress)}%"></span></span>
                <span class="frac">{cell.progress.done}/{cell.progress.total}</span>
              </span>
            {/if}
            {#if note}
              <span class="note">
                <svg aria-hidden="true" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"
                  ><path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" /><path d="M14 3v6h6M8 13h8M8 17h5" /></svg
                >
                <span class="note-text">{note}</span>
              </span>
            {/if}
          </button>
        {/each}
      </div>
    </section>
  {/each}
</div>

<style>
  .board {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
    align-items: start;
  }
  .column {
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
    border-radius: var(--hm-radius-lg);
    display: flex;
    flex-direction: column;
    min-height: 120px;
    max-height: 62vh;
  }
  h3 {
    padding: 14px 14px 4px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--hm-text-muted);
  }
  .count {
    color: var(--hm-text-faint);
    font-variant-numeric: tabular-nums;
  }
  .cards {
    overflow-y: auto;
    /* Room for the selected card's 6px ring, which the scroll box would clip. */
    padding: 6px 10px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .card {
    width: 100%;
    min-height: 0;
    padding: 10px 12px;
    flex-direction: column;
    align-items: stretch;
    justify-content: flex-start;
    gap: 8px;
    text-align: left;
    font-weight: 400;
    line-height: 1.25;
  }
  .name {
    font-weight: 600;
    color: var(--hm-text);
  }
  .lock {
    margin-right: 6px;
    vertical-align: -1px;
  }
  .needs {
    font-size: 12px;
    color: var(--hm-text-dim);
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--hm-text-muted);
  }
  .bar {
    flex: 1;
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
  .note {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-size: 12px;
    color: var(--hm-text-muted);
  }
  .note svg {
    flex: none;
  }
  .note-text {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .card.doing {
    border-color: color-mix(in srgb, var(--hm-accent) 45%, var(--hm-line-chip));
  }
  .card.done {
    background: color-mix(in srgb, var(--hm-accent) 16%, var(--hm-surface));
    border-color: color-mix(in srgb, var(--hm-accent) 60%, var(--hm-surface));
  }
  .card.locked {
    background: transparent;
    border-color: #1f242d;
  }
  .card.locked .name {
    color: var(--hm-text-faint);
  }
  .card.locked .bar,
  .card.todo .bar > span {
    visibility: hidden;
  }
  .card.selected {
    box-shadow:
      0 0 0 2px var(--hm-accent),
      0 0 0 6px color-mix(in srgb, var(--hm-accent) 18%, transparent);
  }

  @media (max-width: 760px) {
    .board {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
