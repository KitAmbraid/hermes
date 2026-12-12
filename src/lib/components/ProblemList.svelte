<script lang="ts">
  import type { Problem } from "../types";

  let { problems }: { problems: Problem[] } = $props();
</script>

<ul class="problems">
  {#each problems as problem, i (i)}
    <li>
      <span class="message">{problem.message}</span>
      {#if problem.hint}
        <span class="hint">{problem.hint}</span>
      {/if}
      {#if problem.line > 0}
        <span class="where">line {problem.line} · {problem.path}</span>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .problems {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  li {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px 12px;
    border-radius: var(--hm-radius-sm);
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
  }
  .hint {
    color: var(--hm-text-muted);
    font-size: 13px;
  }
  .where {
    color: var(--hm-text-dim);
    font: 12px/1.4 ui-monospace, "JetBrains Mono", monospace;
  }
</style>
