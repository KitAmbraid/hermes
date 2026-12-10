<script lang="ts">
  import type { ObjectiveView } from "../types";

  let {
    stageLabel,
    variantLabel,
    objectives,
    onChange,
    onClose,
  }: {
    stageLabel: string;
    variantLabel: string;
    objectives: ObjectiveView[];
    onChange: (objective: ObjectiveView, value: number) => void;
    onClose: () => void;
  } = $props();
</script>

<section class="stage-detail">
  <header>
    <h2>{stageLabel} — {variantLabel}</h2>
    <button type="button" onclick={onClose}>Close</button>
  </header>
  <ul>
    {#each objectives as objective (`${objective.groupId ?? ""}:${objective.id}`)}
      <li>
        {#if objective.groupLabel}
          <span class="group-label">{objective.groupLabel}</span>
        {/if}
        <span class="label">{objective.label}</span>
        {#if objective.kind === "check"}
          <input
            type="checkbox"
            checked={objective.value === 1}
            onchange={(e) => onChange(objective, e.currentTarget.checked ? 1 : 0)}
          />
        {:else}
          <input
            type="number"
            min="0"
            max={objective.target ?? undefined}
            value={objective.value}
            onchange={(e) => onChange(objective, Number(e.currentTarget.value))}
          />
          <span>/ {objective.target}</span>
        {/if}
        {#if objective.costs.length > 0}
          <span class="costs">
            {objective.costs.map((c) => `${c.label} x${c.qty}`).join(", ")}
          </span>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  .stage-detail {
    border: 1px solid #ccc;
    padding: 1rem;
    margin-top: 1rem;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .group-label {
    font-weight: 600;
    margin-right: 0.5rem;
  }
  .costs {
    color: #666;
    margin-left: 0.5rem;
  }
</style>
