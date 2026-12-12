<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { listTrackers } from "$lib/api";
  import type { TrackerSummary } from "$lib/types";
  import NewTrackerDialog from "$lib/components/NewTrackerDialog.svelte";

  let trackers = $state<TrackerSummary[]>([]);
  let showNew = $state(false);

  onMount(async () => {
    trackers = await listTrackers();
  });

  function onCreated(trackerId: string) {
    showNew = false;
    goto(`/tracker/${trackerId}`);
  }
</script>

<main>
  <h1>Trackers</h1>
  <ul>
    {#each trackers as tracker (tracker.id)}
      <li><a href={`/tracker/${tracker.id}`}>{tracker.name}</a></li>
    {/each}
  </ul>
  <button type="button" onclick={() => (showNew = true)}>New tracker</button>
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
  h1 {
    font-size: 28px;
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
  li a {
    display: flex;
    align-items: center;
    min-height: 52px;
    padding: 0 16px;
    border-radius: 12px;
    background: var(--hm-surface);
    border: 1px solid var(--hm-line);
    color: var(--hm-text);
    font-weight: 500;
    text-decoration: none;
  }
  li a:hover {
    background: var(--hm-raised);
    border-color: var(--hm-line-hover);
  }
</style>
