<script lang="ts">
  import { page } from "$app/state";
  import type { Fraction, TrackerView } from "../types";

  let {
    title = null,
    view = null,
  }: {
    title?: string | null;
    view?: TrackerView | null;
  } = $props();

  function overallProgress(view: TrackerView): Fraction {
    let done = 0;
    let total = 0;
    for (const stage of view.stages) {
      for (const cell of stage.perVariant) {
        done += cell.progress.done;
        total += cell.progress.total;
      }
    }
    return { done, total };
  }

  let overall = $derived(view ? overallProgress(view) : null);
  let path = $derived(page.url.pathname);
  let onPacks = $derived(path === "/packs" || path.startsWith("/packs/"));
</script>

<header class="app-header">
  <div class="start">
    <a class="brand" href="/">
      <svg aria-hidden="true" width="28" height="28" viewBox="0 0 32 32" fill="none"
        ><rect x="1" y="1" width="30" height="30" rx="9" fill="var(--hm-raised)" stroke="var(--hm-line-chip)" /><path
          d="M10 9v14M22 9v14M10 16h12"
          stroke="var(--hm-accent)"
          stroke-width="2.6"
          stroke-linecap="round"
        /></svg
      >
      <span>Hermes</span>
    </a>
    <nav class="nav" aria-label="Main">
      <a href="/" aria-current={onPacks ? undefined : "page"}>Trackers</a>
      <a href="/packs" aria-current={onPacks ? "page" : undefined}>Packs</a>
    </nav>
    {#if title}
      <span class="divider" aria-hidden="true"></span>
      <span class="context">
        <span class="context-label">Tracker</span>
        {title}
      </span>
    {/if}
  </div>

  {#if view && overall}
    <div class="end">
      <ul class="legend" aria-label="Legend">
        <li><span class="swatch progress"></span>In progress</li>
        <li><span class="swatch done"></span>Complete</li>
        <li><span class="swatch todo"></span>Not started</li>
        <li><span class="swatch locked"></span>Locked</li>
      </ul>
      <div class="overall">
        <span class="overall-label">Overall</span>
        <span class="overall-count"
          >{overall.done.toLocaleString()} <span class="of">/ {overall.total.toLocaleString()}</span></span
        >
      </div>
    </div>
  {/if}
</header>

<style>
  .app-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 24px 28px 0;
  }

  .start,
  .end {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
  }
  .start {
    gap: 16px;
    /* Same height as the tracker chip, so the brand sits at the same place on every page. */
    min-height: 40px;
  }
  .end {
    gap: 20px;
  }

  .brand {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    color: var(--hm-text);
    text-decoration: none;
    font-family: var(--hm-font-display);
    font-weight: 700;
    font-size: 20px;
    letter-spacing: -0.01em;
    border-radius: var(--hm-radius-sm);
  }
  .brand:hover {
    color: var(--hm-text);
  }

  .nav {
    display: flex;
    gap: 4px;
    padding: 4px;
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
    border-radius: var(--hm-radius);
  }
  .nav a {
    display: inline-flex;
    align-items: center;
    min-height: 32px;
    padding: 0 14px;
    border-radius: 7px;
    color: var(--hm-text-muted);
    text-decoration: none;
    font-weight: 500;
  }
  .nav a:hover {
    color: var(--hm-text);
  }
  .nav a[aria-current="page"] {
    background: var(--hm-control);
    color: var(--hm-text);
    font-weight: 600;
  }

  .divider {
    width: 1px;
    height: 24px;
    background: var(--hm-line);
  }

  .context {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    padding: 0 14px;
    border-radius: var(--hm-radius);
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
    font-weight: 500;
  }
  .context-label,
  .overall-label {
    font-size: 12px;
    color: var(--hm-text-muted);
  }
  .context-label {
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .legend {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    font-size: 12px;
    color: var(--hm-text-muted);
  }
  .legend li {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    border: 1px solid transparent;
  }
  .swatch.progress {
    background: var(--hm-raised);
    border-color: var(--hm-accent);
  }
  .swatch.done {
    background: var(--hm-accent);
  }
  .swatch.todo {
    background: var(--hm-raised);
    border-color: var(--hm-line-strong);
  }
  .swatch.locked {
    border-color: var(--hm-line-chip);
  }

  .overall {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 14px;
    border-radius: var(--hm-radius);
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
  }
  .overall-count {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .of {
    color: var(--hm-text-muted);
    font-weight: 500;
  }
</style>
