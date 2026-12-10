<script lang="ts">
  import { listPacks, getPackVariants, createTracker } from "../api";
  import type { PackSummary, VariantOption } from "../types";

  let { onCreated }: { onCreated: (trackerId: string) => void } = $props();

  let packs = $state<PackSummary[]>([]);
  let variants = $state<VariantOption[]>([]);
  let selectedPackId = $state("");
  let selectedVariantIds = $state<string[]>([]);
  let name = $state("");

  listPacks().then((p) => (packs = p));

  async function onPackChange() {
    selectedVariantIds = [];
    variants = selectedPackId ? await getPackVariants(selectedPackId) : [];
  }

  function toggleVariant(id: string) {
    selectedVariantIds = selectedVariantIds.includes(id)
      ? selectedVariantIds.filter((v) => v !== id)
      : [...selectedVariantIds, id];
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const trackerId = await createTracker(selectedPackId, name, selectedVariantIds);
    onCreated(trackerId);
  }
</script>

<form onsubmit={submit}>
  <label>
    Name
    <input bind:value={name} required />
  </label>
  <label>
    Pack
    <select bind:value={selectedPackId} onchange={onPackChange} required>
      <option value="" disabled selected>Choose a pack</option>
      {#each packs as pack (pack.id)}
        <option value={pack.id}>{pack.name}</option>
      {/each}
    </select>
  </label>
  {#if variants.length > 0}
    <fieldset>
      <legend>Variants</legend>
      {#each variants as variant (variant.id)}
        <label>
          <input
            type="checkbox"
            checked={selectedVariantIds.includes(variant.id)}
            onchange={() => toggleVariant(variant.id)}
          />
          {variant.label}
        </label>
      {/each}
    </fieldset>
  {/if}
  <button type="submit" disabled={!selectedPackId || selectedVariantIds.length === 0}>
    Create tracker
  </button>
</form>
