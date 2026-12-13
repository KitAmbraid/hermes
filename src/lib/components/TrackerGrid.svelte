<script lang="ts">
  import { tick } from "svelte";
  import { flip } from "svelte/animate";
  import type { Fraction, TrackerView } from "../types";
  import { moveTo, withVariantOrder } from "../variantOrder";

  let {
    view,
    onCellClick,
    onReorder,
    selected = null,
  }: {
    view: TrackerView;
    onCellClick: (stageId: string, variantId: string) => void;
    /** Called with the full new column order once the user moves a variant. */
    onReorder?: (variantIds: string[]) => void;
    selected?: { stageId: string; variantId: string } | null;
  } = $props();

  // Reordering: drag a column header sideways, or focus it and use the arrow keys.
  // While dragging, `draft` holds the live order so the columns follow the pointer;
  // it is handed to onReorder when the pointer is released.
  const DRAG_THRESHOLD = 4;
  let gridEl: HTMLElement | undefined = $state();
  let draft = $state<string[] | null>(null);
  let draggingId = $state<string | null>(null);
  let press: { id: string; pointerId: number; startX: number; slots: DOMRect[] } | null = null;

  let shown = $derived(draft ? withVariantOrder(view, draft) : view);
  let reorderable = $derived(!!onReorder && view.variants.length > 1);

  function currentOrder(): string[] {
    return view.variants.map((v) => v.id);
  }

  function headerCells(): HTMLElement[] {
    return gridEl ? Array.from(gridEl.querySelectorAll<HTMLElement>("th[data-variant]")) : [];
  }

  function onHandlePointerDown(e: PointerEvent, id: string) {
    if (!reorderable || e.button !== 0) return;
    // Column positions are measured once, so the drop target doesn't jump while columns animate.
    press = {
      id,
      pointerId: e.pointerId,
      startX: e.clientX,
      slots: headerCells().map((th) => th.getBoundingClientRect()),
    };
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
  }

  function onHandlePointerMove(e: PointerEvent) {
    if (!press || e.pointerId !== press.pointerId) return;
    if (!draggingId) {
      if (Math.abs(e.clientX - press.startX) < DRAG_THRESHOLD) return;
      draggingId = press.id;
      draft = currentOrder();
    }
    const { slots } = press;
    let target = slots.findIndex((r) => e.clientX < r.right);
    if (target === -1) target = slots.length - 1;
    if (draft && draft.indexOf(press.id) !== target) {
      draft = moveTo(draft, press.id, target);
    }
  }

  function onHandlePointerUp(e: PointerEvent) {
    if (!press || e.pointerId !== press.pointerId) return;
    const order = draft;
    endDrag();
    if (order && order.join("\n") !== currentOrder().join("\n")) onReorder?.(order);
  }

  function endDrag() {
    press = null;
    draft = null;
    draggingId = null;
  }

  async function onHandleKeydown(e: KeyboardEvent, id: string) {
    if (!reorderable) return;
    const order = currentOrder();
    const from = order.indexOf(id);
    const to =
      e.key === "ArrowLeft" ? from - 1
      : e.key === "ArrowRight" ? from + 1
      : e.key === "Home" ? 0
      : e.key === "End" ? order.length - 1
      : null;
    if (to === null) return;
    e.preventDefault();
    if (to < 0 || to >= order.length || to === from) return;
    onReorder?.(moveTo(order, id, to));
    // Moving the header in the DOM can drop focus; put it back so arrows keep working.
    await tick();
    gridEl?.querySelector<HTMLElement>(`th[data-variant="${CSS.escape(id)}"] .col-handle`)?.focus();
  }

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

<div class="grid-card" class:reordering={!!draggingId} bind:this={gridEl}>
  <table class="tracker-grid">
    <thead>
      <tr>
        <th class="corner"></th>
        {#each shown.variants as variant, i (variant.id)}
          <th scope="col" data-variant={variant.id} class:dragging={draggingId === variant.id} animate:flip={{ duration: 160 }}>
            {#if reorderable}
              <button
                type="button"
                class="col-handle"
                title="Drag to reorder"
                aria-label="{variant.label}, column {i + 1} of {shown.variants.length}. Move with the arrow keys."
                onpointerdown={(e) => onHandlePointerDown(e, variant.id)}
                onpointermove={onHandlePointerMove}
                onpointerup={onHandlePointerUp}
                onpointercancel={endDrag}
                onkeydown={(e) => onHandleKeydown(e, variant.id)}
                ><svg class="grip" aria-hidden="true" width="8" height="12" viewBox="0 0 8 12" fill="currentColor"
                  ><circle cx="2" cy="2" r="1.1" /><circle cx="6" cy="2" r="1.1" /><circle cx="2" cy="6" r="1.1" /><circle
                    cx="6"
                    cy="6"
                    r="1.1"
                  /><circle cx="2" cy="10" r="1.1" /><circle cx="6" cy="10" r="1.1" /></svg
                ><span>{variant.label}</span></button
              >
            {:else}
              {variant.label}
            {/if}
          </th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each shown.stages as stage (stage.id)}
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
            <td
              class:dragging={draggingId === cell.variantId}
              class:skipped={cell.skipped}
              animate:flip={{ duration: 160 }}
            >
              {#if !cell.skipped}<button
                type="button"
                class="chip {cell.locked ? 'locked' : cellState(cell.progress)}"
                class:selected={isSelected}
                aria-pressed={isSelected}
                disabled={cell.locked}
                onclick={() => onCellClick(stage.id, cell.variantId)}
                >{cell.progress.done}/{cell.progress.total}<span class="bar" aria-hidden="true"
                  ><span style:width="{percent(cell.progress)}%"></span></span
                ></button
              >{/if}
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

  /* Column header doubles as the drag handle for reordering variants. */
  .col-handle {
    position: relative;
    min-height: 0;
    padding: 4px 14px;
    gap: 0;
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--hm-radius-sm);
    font: inherit;
    letter-spacing: inherit;
    color: inherit;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .col-handle:hover:not(:disabled) {
    background: var(--hm-raised);
    border-color: var(--hm-line-chip);
    color: var(--hm-text);
  }
  .grip {
    position: absolute;
    left: 4px;
    top: 50%;
    transform: translateY(-50%);
    opacity: 0;
    color: var(--hm-text-faint);
    transition: opacity 0.15s;
  }
  .col-handle:hover .grip,
  .col-handle:focus-visible .grip,
  th.dragging .grip {
    opacity: 1;
  }
  th.dragging .col-handle {
    background: color-mix(in srgb, var(--hm-accent) 14%, var(--hm-raised));
    border-color: color-mix(in srgb, var(--hm-accent) 55%, var(--hm-line-chip));
    color: var(--hm-accent);
  }
  th.dragging,
  td.dragging {
    background: color-mix(in srgb, var(--hm-accent) 5%, transparent);
  }
  .reordering,
  .reordering * {
    cursor: grabbing !important;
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
