<script lang="ts">
  import "../app.css";
  import AppHeader from "$lib/components/AppHeader.svelte";
  import { header } from "$lib/header.svelte";

  let { children } = $props();
</script>

<AppHeader title={header.title} view={header.view} />
{@render children()}
