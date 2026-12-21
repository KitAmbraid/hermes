<script lang="ts">
  import "../app.css";
  import { onMount } from "svelte";
  import AppHeader from "$lib/components/AppHeader.svelte";
  import UpdateDialog from "$lib/components/UpdateDialog.svelte";
  import { header } from "$lib/header.svelte";
  import { checkForUpdate, type FoundUpdate } from "$lib/updateCheck";

  let { children } = $props();

  let found = $state<FoundUpdate | null>(null);

  onMount(() => {
    checkForUpdate().then((result) => (found = result));
  });
</script>

<AppHeader title={header.title} view={header.view} />
{@render children()}

{#if found}
  <UpdateDialog update={found.update} kind={found.kind} onClose={() => (found = null)} />
{/if}
