<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { deleteTracker, listPackEntries, listPacks, listTrackers } from "$lib/api";
  import { missingPackBanners, type MissingBanner } from "$lib/missingPacks";
  import type { PackEntry, TrackerSummary } from "$lib/types";
  import NewTrackerDialog from "$lib/components/NewTrackerDialog.svelte";
  import MissingPackBanner from "$lib/components/MissingPackBanner.svelte";

  let trackers = $state<TrackerSummary[]>([]);
  let entries = $state<PackEntry[]>([]);
  let hasPacks = $state(false);
  let showNew = $state(false);

  let banners = $derived(missingPackBanners(trackers, entries));

  async function refresh() {
    const [t, packs, library] = await Promise.all([listTrackers(), listPacks(), listPackEntries()]);
    trackers = t;
    hasPacks = packs.length > 0;
    entries = library.entries;
  }

  onMount(refresh);

  function onCreated(trackerId: string) {
    showNew = false;
    goto(`/tracker/${trackerId}`);
  }

  function runAction(banner: MissingBanner) {
    goto(banner.action.kind === "add" ? "/packs?add=1" : "/packs");
  }

  async function onDelete(tracker: TrackerSummary) {
    if (!window.confirm(`Delete ${tracker.name}? Its progress is gone for good.`)) return;
    await deleteTracker(tracker.id);
    await refresh();
  }
</script>

<main>
  <div class="top">
    <h1>Trackers</h1>
    <button type="button" disabled={!hasPacks} onclick={() => (showNew = true)}>New tracker</button>
  </div>
  {#each banners as banner (banner.packId)}
    <MissingPackBanner {banner} onAction={() => runAction(banner)} />
  {/each}
  <ul>
    {#each trackers as tracker (tracker.id)}
      <li class:missing={tracker.packMissing}>
        {#if tracker.packMissing}
          <button
            type="button"
            class="row"
            onclick={() => {
              const banner = banners.find((b) => b.packId === tracker.packId);
              if (banner) runAction(banner);
            }}
          >
            <span class="name">{tracker.name}</span>
            <span class="meta">
              <span>{tracker.variantCount} variants · {tracker.percentDone ?? 0}% done</span>
              <span class="pack-id">{tracker.packId}</span>
            </span>
          </button>
          <span class="badge">Pack missing</span>
          <button type="button" class="delete" aria-label={`Delete tracker ${tracker.name}`} onclick={() => onDelete(tracker)}>
            Delete tracker
          </button>
        {:else}
          <a class="row" href={`/tracker/${tracker.id}`}>
            <span class="name">{tracker.name}</span>
            <span class="meta">
              <span>{tracker.variantCount} variants · {tracker.percentDone ?? 0}% done</span>
            </span>
          </a>
        {/if}
      </li>
    {/each}
  </ul>
  {#if showNew}
    <NewTrackerDialog {onCreated} />
  {/if}
</main>

<style>
  main {
    max-width: 720px;
    margin: 0 auto;
    padding: 32px 28px 40px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 20px;
  }
  .top {
    width: 100%;
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }
  h1 {
    font-size: 28px;
    margin: 0;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-right: 12px;
    border-radius: 12px;
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
  }
  li:hover {
    background: var(--hm-raised);
    border-color: var(--hm-line-hover);
  }
  .row {
    all: unset;
    box-sizing: border-box;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px 16px;
    min-height: 52px;
    justify-content: center;
    color: var(--hm-text);
    cursor: pointer;
  }
  .name {
    font-weight: 500;
  }
  li.missing .name {
    color: var(--hm-text-muted);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    font-size: 13px;
    color: var(--hm-text-dim);
  }
  .pack-id {
    font-family: "JetBrains Mono", monospace;
    font-size: 12px;
  }
  .badge {
    padding: 5px 10px;
    border-radius: 8px;
    background: rgba(233, 185, 99, 0.08);
    border: 1px solid rgba(233, 185, 99, 0.35);
    color: #e9b963;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }
  .delete {
    all: unset;
    cursor: pointer;
    padding: 8px 12px;
    border-radius: 8px;
    color: var(--hm-text-muted);
    font-size: 13px;
    font-weight: 500;
  }
  .delete:hover {
    color: var(--hm-danger);
  }
  .delete:focus-visible,
  .row:focus-visible {
    outline: 2px solid var(--hm-accent);
  }
</style>
