<script lang="ts">
  import type { PackDiff, StepRef } from "../types";

  let { diff }: { diff: PackDiff } = $props();

  let open = $state(false);

  const path = (s: StepRef) => [s.stage, s.group, s.step].filter((p) => p !== null).join(" › ");

  const lists = $derived(
    [
      ["Stages added", diff.stagesAdded],
      ["Stages removed", diff.stagesRemoved],
      ["Variants added", diff.variantsAdded],
      ["Variants removed", diff.variantsRemoved],
      ["Unlock rules changed", diff.lockingChanged],
    ].filter(([, items]) => items.length > 0) as [string, string[]][],
  );
  const hasSteps = $derived(
    diff.stepsAdded.length + diff.stepsChanged.length + diff.stepsRemoved.length > 0,
  );
  const nothingStructural = $derived(!hasSteps && lists.length === 0);
</script>

<div class="summary">
  {#if hasSteps}
    <ul class="rows">
      {#if diff.stepsAdded.length > 0}
        <li>
          <span class="sym add" aria-hidden="true">+</span>
          <span class="what">{diff.stepsAdded.length} steps added</span>
          <span class="effect">Start at 0 in every tracker</span>
        </li>
      {/if}
      {#if diff.stepsChanged.length > 0}
        <li>
          <span class="sym" aria-hidden="true">~</span>
          <span class="what">{diff.stepsChanged.length} steps renamed or re-targeted</span>
          <span class="effect">Progress kept, capped at new target</span>
        </li>
      {/if}
      {#if diff.stepsRemoved.length > 0}
        <li class="warn">
          <span class="sym remove" aria-hidden="true">−</span>
          <span class="what">{diff.stepsRemoved.length} steps removed</span>
          <span class="effect remove">Progress on them is hidden, not deleted</span>
        </li>
      {/if}
    </ul>
  {/if}

  {#each lists as [label, items] (label)}
    <p class="line">{label}: {items.join(", ")}</p>
  {/each}

  {#if nothingStructural}
    <p class="line">{diff.cosmeticChanged ? "Only text, notes or costs changed." : "Nothing changed."}</p>
  {/if}

  {#if hasSteps}
    <button type="button" class="expander" aria-expanded={open} onclick={() => (open = !open)}>
      See every change
    </button>
    {#if open}
      <ul class="detail">
        {#each diff.stepsAdded as s, i (i)}
          <li><span class="sym add" aria-hidden="true">+</span>{path(s)}</li>
        {/each}
        {#each diff.stepsChanged as c, i (i)}
          <li>
            <span class="sym" aria-hidden="true">~</span>{path(c.after)}
            {#if path(c.before) !== path(c.after)}
              <span class="was">was {path(c.before)}</span>
            {/if}
            {#if c.targetBefore !== c.targetAfter}
              <span class="was">{c.targetBefore ?? "none"} → {c.targetAfter ?? "none"}</span>
            {/if}
          </li>
        {/each}
        {#each diff.stepsRemoved as s, i (i)}
          <li><span class="sym remove" aria-hidden="true">−</span>{path(s)}</li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .summary {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
    border: 1px solid var(--hm-line);
    border-radius: 12px;
    overflow: hidden;
  }
  .rows li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
  }
  .rows li + li {
    border-top: 1px solid var(--hm-line);
  }
  .rows li.warn {
    background: color-mix(in srgb, var(--hm-danger) 6%, transparent);
  }
  .what {
    flex: 1;
  }
  .effect {
    font-size: 13px;
    color: var(--hm-text-muted);
  }
  .effect.remove {
    color: var(--hm-danger);
  }
  .sym {
    width: 22px;
    text-align: center;
    font-weight: 700;
    color: var(--hm-text-muted);
  }
  .sym.add {
    color: var(--hm-accent);
  }
  .sym.remove {
    color: var(--hm-danger);
  }
  .line {
    margin: 0;
    font-size: 13px;
    color: var(--hm-text-muted);
    line-height: 1.5;
  }
  .expander {
    all: unset;
    cursor: pointer;
    align-self: flex-start;
    min-height: 32px;
    display: inline-flex;
    align-items: center;
    color: var(--hm-accent);
    font-size: 13px;
    font-weight: 500;
  }
  .expander:focus-visible {
    outline: 2px solid var(--hm-accent);
    outline-offset: 2px;
  }
  .detail {
    list-style: none;
    margin: 0;
    padding: 10px 14px;
    max-height: 220px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    border-radius: var(--hm-radius);
    font-size: 13px;
  }
  .was {
    margin-left: 8px;
    color: var(--hm-text-dim);
  }
</style>
