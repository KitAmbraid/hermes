<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import type { CostLine, Fraction, MaterialGroup, ObjectiveView } from "../types";

  let {
    stageLabel,
    variantLabel,
    objectives,
    materials = [],
    progress = null,
    onChange,
    onClose,
    onCompleteAll,
    readOnly = false,
    note = null,
    onNoteChange,
    openGroups = [],
    onGroupToggle,
    onCompleteGroup,
  }: {
    stageLabel: string;
    variantLabel: string;
    objectives: ObjectiveView[];
    materials?: MaterialGroup[];
    progress?: Fraction | null;
    onChange: (objective: ObjectiveView, value: number) => void;
    onClose: () => void;
    /** Marks every step done. The button is shown only when this is given. */
    onCompleteAll?: () => void;
    /** Steps can't be changed (a locked stage); the note still can. */
    readOnly?: boolean;
    note?: string | null;
    /** Saves the note. The note field is shown only when this is given. */
    onNoteChange?: (text: string) => void;
    /** Ids of the groups shown open; every other group is closed. */
    openGroups?: string[];
    /** Asks to open or close a group. */
    onGroupToggle?: (groupId: string, open: boolean) => void;
    /** Marks every step of one group done. Its button is shown only when this is given. */
    onCompleteGroup?: (groupId: string) => void;
  } = $props();

  const NOTE_DEBOUNCE_MS = 500;
  let draft = $state(untrack(() => note ?? ""));
  let lastSent = untrack(() => note ?? "");
  let timer: ReturnType<typeof setTimeout> | undefined;
  // The save callback from when the edit was made, so a pending edit
  // never lands on a stage selected afterwards.
  let saveTo: ((text: string) => void) | undefined;

  // Take the server's note when it changes, unless an edit is waiting to be saved.
  $effect(() => {
    const incoming = note ?? "";
    if (timer === undefined && incoming !== untrack(() => draft)) {
      draft = incoming;
      lastSent = incoming;
    }
  });

  function noteInput(text: string) {
    draft = text;
    saveTo = onNoteChange;
    clearTimeout(timer);
    timer = setTimeout(flushNote, NOTE_DEBOUNCE_MS);
  }

  function flushNote() {
    clearTimeout(timer);
    timer = undefined;
    if (saveTo && draft !== lastSent) {
      lastSent = draft;
      saveTo(draft);
    }
  }

  function close() {
    flushNote();
    onClose();
  }

  onDestroy(flushNote);

  let complete = $derived(!progress || progress.done >= progress.total);

  function isComplete(objective: ObjectiveView): boolean {
    if (objective.kind === "check") return objective.value >= 1;
    return objective.target != null && objective.value >= objective.target;
  }

  // Same weighting as the backend's cell progress: a check is worth 1, a counter its target.
  function sectionDone(objectives: ObjectiveView[]): number {
    return objectives.reduce((sum, o) => sum + Math.min(o.value, o.target ?? 1), 0);
  }

  function sectionTotal(objectives: ObjectiveView[]): number {
    return objectives.reduce((sum, o) => sum + (o.target ?? 1), 0);
  }

  function step(objective: ObjectiveView, delta: number) {
    let next = Math.max(0, objective.value + delta);
    if (objective.target != null) next = Math.min(objective.target, next);
    if (next !== objective.value) onChange(objective, next);
  }

  let percent = $derived(
    progress && progress.total > 0 ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : 0,
  );

  interface Section {
    key: string;
    id: string | null;
    label: string | null;
    objectives: ObjectiveView[];
    materials: CostLine[];
  }

  // Objectives arrive flat in pack order. Each group becomes one section, and
  // each run of ungrouped steps between groups another, so order is kept.
  // A group's own materials are attached to its section.
  let sections = $derived.by(() => {
    const out: Section[] = [];
    for (const objective of objectives) {
      const last = out.at(-1);
      if (last && last.id === objective.groupId) {
        last.objectives.push(objective);
        continue;
      }
      out.push({
        key: objective.groupId ? `group:${objective.groupId}` : `steps:${out.length}`,
        id: objective.groupId,
        label: objective.groupLabel,
        objectives: [objective],
        materials: [],
      });
    }
    for (const material of materials) {
      if (material.groupId) {
        const section = out.find((s) => s.id === material.groupId);
        if (section) section.materials = material.costs;
      }
    }
    return out;
  });

  let stageMaterials = $derived(
    materials.filter((m) => !m.groupId || !sections.some((s) => s.id === m.groupId)),
  );
</script>

{#snippet whereTo(source: string | null, note: string | null)}
  {#if source}
    <span class="source">
      <svg aria-hidden="true" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"
        ><path d="M12 21s-7-6.2-7-11.5a7 7 0 0 1 14 0C19 14.8 12 21 12 21z" /><circle cx="12" cy="9.5" r="2.5" /></svg
      >
      {source}
    </span>
  {/if}
  {#if note}
    <span class="note">{note}</span>
  {/if}
{/snippet}

{#snippet objectiveRow(objective: ObjectiveView)}
  {@const inputId = `objective-${objective.groupId ?? ""}-${objective.id}`}
  <li class:complete={isComplete(objective)}>
    {#if objective.kind === "check"}
      <label class="check" for={inputId}>
        <input
          id={inputId}
          class="box"
          type="checkbox"
          checked={objective.value >= 1}
          disabled={readOnly}
          onchange={(e) => onChange(objective, e.currentTarget.checked ? 1 : 0)}
        />
        <span class="text">
          <span class="label">{objective.label}</span>
          {@render whereTo(objective.source, objective.note)}
          {#if objective.costs.length > 0}
            <span class="costs">
              {objective.costs.map((c) => `${c.label} x${c.qty}`).join(", ")}
            </span>
          {/if}
        </span>
      </label>
    {:else}
      {@const target = objective.target ?? 0}
      <span class="lead">
        <input
          id="{inputId}-done"
          class="box"
          type="checkbox"
          aria-label="Complete {objective.label}"
          checked={objective.value >= target}
          disabled={readOnly}
          onchange={(e) => onChange(objective, e.currentTarget.checked ? target : 0)}
        />
        <span class="text">
          <label class="label" for={inputId}>{objective.label}</label>
          {@render whereTo(objective.source, objective.note)}
          {#if objective.costs.length > 0}
            <span class="costs">
              {objective.costs.map((c) => `${c.label} x${c.qty}`).join(", ")}
            </span>
          {/if}
        </span>
      </span>
      <span class="stepper">
        <button
          type="button"
          aria-label="Decrease {objective.label}"
          disabled={readOnly || objective.value <= 0}
          onclick={() => step(objective, -1)}
        >
          <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"
            ><path d="M5 12h14" /></svg
          >
        </button>
        <input
          id={inputId}
          type="number"
          min="0"
          max={objective.target ?? undefined}
          value={objective.value}
          disabled={readOnly}
          onchange={(e) => onChange(objective, Number(e.currentTarget.value))}
        />
        <span class="of">/ {objective.target}</span>
        <button
          type="button"
          aria-label="Increase {objective.label}"
          disabled={readOnly || (objective.target != null && objective.value >= objective.target)}
          onclick={() => step(objective, 1)}
        >
          <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"
            ><path d="M12 5v14M5 12h14" /></svg
          >
        </button>
      </span>
    {/if}
  </li>
{/snippet}

{#snippet costList(costs: CostLine[])}
  <ul>
    {#each costs as cost, i (`${cost.label}:${i}`)}
      <li class="material">
        <span class="text">
          <span class="label">{cost.label} <span class="qty">×{cost.qty}</span></span>
        </span>
      </li>
    {/each}
  </ul>
{/snippet}


<section class="stage-detail">
  <header>
    <div class="heading">
      <h2>
        {stageLabel}{#if variantLabel}<span class="sep"> — </span>{variantLabel}{/if}
      </h2>
      {#if progress && progress.total > 0}
        <div class="progress">
          <div class="track" aria-hidden="true"><span style:width="{percent}%"></span></div>
          <span class="count">{progress.done} <span class="of">/ {progress.total}</span></span>
        </div>
      {/if}
    </div>
    <div class="actions">
      {#if onCompleteAll}
        <button type="button" disabled={complete || readOnly} onclick={onCompleteAll}>
          <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"
            ><path d="M5 12.5l4.5 4.5L19 7.5" /></svg
          >
          Mark all done
        </button>
      {/if}
      <button type="button" onclick={close}>
        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"
          ><path d="M6 6l12 12M18 6L6 18" /></svg
        >
        Close
      </button>
    </div>
  </header>
  {#if onNoteChange}
    <label class="note-field">
      <span class="note-label">Note</span>
      <textarea
        rows="2"
        placeholder="Where the materials are, what's left to do…"
        value={draft}
        oninput={(e) => noteInput(e.currentTarget.value)}
        onblur={flushNote}
      ></textarea>
    </label>
  {/if}
  {#each sections as section (section.key)}
    {#if section.id}
      {@const groupId = section.id}
      {@const open = openGroups.includes(groupId)}
      {@const done = sectionDone(section.objectives)}
      {@const total = sectionTotal(section.objectives)}
      <section class="group" class:open aria-label={section.label ?? groupId}>
        <header class="group-header">
          <h3>
            <button
              type="button"
              class="toggle"
              aria-expanded={open}
              aria-controls="group-body-{groupId}"
              onclick={() => onGroupToggle?.(groupId, !open)}
            >
              <svg class="chevron" aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"
                ><path d="M9 6l6 6-6 6" /></svg
              >
              {section.label}
            </button>
          </h3>
          <span class="count">
            {done}
            <span class="of">/ {total}</span>
          </span>
          {#if onCompleteGroup}
            <button
              type="button"
              class="group-complete"
              disabled={readOnly || done >= total}
              onclick={() => onCompleteGroup(groupId)}
            >
              <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"
                ><path d="M5 12.5l4.5 4.5L19 7.5" /></svg
              >
              Mark all done
            </button>
          {/if}
        </header>
        {#if open}
          <div class="group-body" id="group-body-{groupId}">
            <ul class="steps">
              {#each section.objectives as objective (objective.id)}
                {@render objectiveRow(objective)}
              {/each}
            </ul>
            {#if section.materials.length > 0}
              <div class="group-materials">
                <span class="group-label">Materials</span>
                {@render costList(section.materials)}
              </div>
            {/if}
          </div>
        {/if}
      </section>
    {:else}
      <ul class="steps">
        {#each section.objectives as objective (objective.id)}
          {@render objectiveRow(objective)}
        {/each}
      </ul>
    {/if}
  {/each}
  {#if stageMaterials.length > 0}
    <div class="materials">
      <h3>Materials</h3>
      {#each stageMaterials as material (material.groupId ?? "")}
        <div class="material-group">
          {#if material.groupLabel}
            <span class="group-label">{material.groupLabel}</span>
          {/if}
          {@render costList(material.costs)}
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .note-field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .note-label {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--hm-text-muted);
  }
  .note-field textarea {
    font: inherit;
    color: var(--hm-text);
    background: var(--hm-bg);
    border: 1px solid var(--hm-line);
    border-radius: var(--hm-radius);
    padding: 8px 10px;
    resize: vertical;
    min-height: 2.6em;
  }
  .note-field textarea:focus {
    outline: none;
    border-color: var(--hm-accent);
  }
  .stage-detail {
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
    border-radius: var(--hm-radius-lg);
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  header {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .heading {
    flex: 1;
    min-width: 240px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h2 {
    font-size: 28px;
    line-height: 1.15;
  }
  .sep,
  .of {
    color: var(--hm-text-muted);
    font-weight: 500;
  }

  .progress {
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: 420px;
  }
  .track {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: var(--hm-control);
    overflow: hidden;
  }
  .track > span {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--hm-accent);
  }
  .count {
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
    gap: 8px;
  }
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 52px;
    padding: 6px 14px;
    border-radius: 12px;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    font-weight: 500;
  }
  li.complete {
    background: #171b22;
  }
  li.complete .label {
    color: var(--hm-text-muted);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .group-label {
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--hm-text-muted);
  }
  .costs {
    font-size: 12px;
    font-weight: 400;
    color: var(--hm-text-muted);
  }

  .check {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 40px;
    cursor: pointer;
  }
  .lead {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .box {
    appearance: none;
    margin: 0;
    flex: none;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    border: 1.5px solid #4a5363;
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .box:checked {
    background: var(--hm-accent);
    border-color: var(--hm-accent);
  }
  .box:checked::after {
    content: "";
    width: 10px;
    height: 5px;
    border: solid var(--hm-on-accent);
    border-width: 0 0 2.5px 2.5px;
    transform: translateY(-1px) rotate(-45deg);
  }

  .stepper {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--hm-text-muted);
  }
  .stepper button {
    width: 32px;
    min-height: 32px;
    height: 32px;
    padding: 0;
    justify-content: center;
    border-radius: var(--hm-radius-sm);
    border-color: transparent;
    background: var(--hm-control);
    color: #c6ccd6;
  }
  .stepper button:hover:not(:disabled) {
    background: var(--hm-line-strong);
    border-color: transparent;
  }
  .stepper input {
    width: 44px;
    min-height: 32px;
    padding: 0 4px;
    text-align: right;
    background: transparent;
    border-color: transparent;
    color: var(--hm-text);
    font-weight: 600;
    appearance: textfield;
    -moz-appearance: textfield;
  }
  .stepper input:hover {
    border-color: var(--hm-line-strong);
  }
  .stepper input::-webkit-inner-spin-button,
  .stepper input::-webkit-outer-spin-button {
    -webkit-appearance: none;
    margin: 0;
  }
  li.complete .stepper input {
    color: var(--hm-accent);
  }

  .materials {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-top: 20px;
    border-top: 1px solid var(--hm-line);
  }
  h3 {
    margin: 0;
    font-size: 16px;
  }
  .material-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  li.material {
    align-items: flex-start;
    padding: 10px 14px;
  }
  .qty {
    color: var(--hm-text-muted);
    font-variant-numeric: tabular-nums;
  }
  .source {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 500;
    color: var(--hm-accent);
  }
  .source svg {
    flex: none;
  }
  .note {
    font-size: 12px;
    font-weight: 400;
    color: var(--hm-text-muted);
  }
  /* Steps are done in order, so they stack in one column. */
  ul.steps {
    grid-template-columns: 1fr;
    max-width: 720px;
  }

  .group {
    max-width: 754px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 16px;
    border-radius: var(--hm-radius-lg);
    background: color-mix(in srgb, var(--hm-raised) 40%, var(--hm-surface));
    border: 1px solid var(--hm-line);
  }
  .group-header {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .group-header h3 {
    flex: 1;
    min-width: 0;
  }
  .toggle {
    width: 100%;
    min-height: 32px;
    padding: 0;
    gap: 8px;
    border: none;
    background: transparent;
    font-size: 16px;
    font-weight: 700;
    text-align: left;
  }
  /* Out-ranks the global button:hover, which would paint it grey. */
  .toggle:hover:not(:disabled) {
    background: transparent;
    border-color: transparent;
    color: var(--hm-accent);
  }
  .chevron {
    flex: none;
    color: var(--hm-text-muted);
    transition: transform 0.15s;
  }
  .group.open .chevron {
    transform: rotate(90deg);
  }
  .group-complete {
    min-height: 32px;
    padding: 0 10px;
    font-size: 13px;
  }
  .group-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .group-materials {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 10px;
    border-top: 1px dashed var(--hm-line);
  }
</style>
