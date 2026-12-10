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
