<script lang="ts">
  import { trackerMeta } from "$lib/trackerMeta";
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { deleteTracker, listPackEntries, listPacks, listTrackers } from "$lib/api";
  import { bannerLink, missingPackBanners, type MissingBanner } from "$lib/missingPacks";
  import { groupTrackers } from "$lib/trackerGroups";
  import type { PackEntry, PackSummary, TrackerSummary } from "$lib/types";
  import ProgressRing from "$lib/components/ProgressRing.svelte";
  import TrackerMenu from "$lib/components/TrackerMenu.svelte";
  import NewTrackerDialog from "$lib/components/NewTrackerDialog.svelte";
  import MissingPackBanner from "$lib/components/MissingPackBanner.svelte";

  let trackers = $state<TrackerSummary[]>([]);
  let entries = $state<PackEntry[]>([]);
  let packs = $state<PackSummary[]>([]);
  let hasPacks = $derived(packs.length > 0);
  let showNew = $state(false);

  let banners = $derived(missingPackBanners(trackers, entries));
  let groups = $derived(groupTrackers(trackers, packs));

  async function refresh() {
    const [t, p, library] = await Promise.all([listTrackers(), listPacks(), listPackEntries()]);
    trackers = t;
    packs = p;
    entries = library.entries;
  }

  onMount(refresh);

  function onCreated(trackerId: string) {
    showNew = false;
    goto(`/tracker/${trackerId}`);
  }

  function runAction(banner: MissingBanner) {
    goto(bannerLink(banner.action).href);
  }

  function openMissing(tracker: TrackerSummary) {
    const banner = banners.find((b) => b.packId === tracker.packId);
    if (banner) runAction(banner);
  }

  function sectionId(index: number) {
    return `tracker-group-${index}`;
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
  {#if groups.missing.length > 0}
    <section class="group" aria-labelledby="tracker-group-missing">
      <header>
        <h2 id="tracker-group-missing" class="warn">Pack missing</h2>
        <span class="count">{groups.missing.length}</span>
      </header>
      <ul>
        {#each groups.missing as tracker (tracker.id)}
          <li class="missing">
            <button type="button" class="row" onclick={() => openMissing(tracker)}>
              <ProgressRing percent={tracker.percentDone} />
              <span class="text">
                <span class="name">{tracker.name}</span>
                <span class="meta">
                  <span>{trackerMeta(tracker)}</span>
                  <span class="pack-id">{tracker.packId}</span>
                </span>
              </span>
            </button>
            <TrackerMenu trackerName={tracker.name} onDelete={() => onDelete(tracker)} />
          </li>
        {/each}
      </ul>
    </section>
  {/if}
  {#each groups.games as group, i (group.game)}
    <section class="group" aria-labelledby={sectionId(i)}>
      <header>
        <h2 id={sectionId(i)}>{group.game}</h2>
        <span class="count">{group.trackers.length}</span>
      </header>
      <ul>
        {#each group.trackers as tracker (tracker.id)}
          <li>
            <a class="row" href={`/tracker/${tracker.id}`}>
              <ProgressRing percent={tracker.percentDone} />
              <span class="text">
                <span class="name">{tracker.name}</span>
                <span class="meta">
                  <span>{trackerMeta(tracker)}</span>
                </span>
              </span>
            </a>
            <TrackerMenu trackerName={tracker.name} onDelete={() => onDelete(tracker)} />
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  {#if showNew}
    <NewTrackerDialog {onCreated} onClose={() => (showNew = false)} />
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
  .group {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .group header {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  h2 {
    font-size: 13px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--hm-text-muted);
  }
  h2.warn {
    color: #e9b963;
  }
  .count {
    min-width: 20px;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    color: var(--hm-text-dim);
    font-size: 12px;
    font-weight: 600;
    text-align: center;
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
    align-items: center;
    gap: 14px;
    padding: 12px 16px;
    min-height: 52px;
    justify-content: center;
    color: var(--hm-text);
    cursor: pointer;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .name {
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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
  .row:focus-visible {
    outline: 2px solid var(--hm-accent);
  }
</style>
