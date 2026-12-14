<script lang="ts">
  import { listPacks, getPackVariants, createTracker } from "../api";
  import type { PackSummary, VariantOption } from "../types";
  import { resolveTrackerName } from "../trackerName";
  import DialogShell from "./DialogShell.svelte";

  let { onCreated, onClose }: { onCreated: (trackerId: string) => void; onClose: () => void } = $props();

  let packs = $state<PackSummary[]>([]);
  let variants = $state<VariantOption[]>([]);
  let selectedPackId = $state("");
  let selectedVariantIds = $state<string[]>([]);
  let name = $state("");

  let packsLoaded = $state(false);

  // A kanban pack has no variants to pick; its tracker gets the pack's one internal variant.
  let selectedPack = $derived(packs.find((p) => p.id === selectedPackId));
  let isKanban = $derived(selectedPack?.packType === "kanban");
  let canCreate = $derived(!!selectedPackId && (isKanban || selectedVariantIds.length > 0));

  // One group per game, in the order games first appear in the list.
  let groups = $derived.by(() => {
    const byGame = new Map<string, PackSummary[]>();
    for (const pack of packs) {
      const list = byGame.get(pack.game);
      if (list) list.push(pack);
      else byGame.set(pack.game, [pack]);
    }
    return [...byGame].map(([game, packs]) => ({ game, packs }));
  });

  listPacks().then((p) => {
    packs = p;
    packsLoaded = true;
  });

  async function onPackChange() {
    selectedVariantIds = [];
    variants = selectedPackId ? await getPackVariants(selectedPackId) : [];
  }

  function toggleVariant(id: string) {
    selectedVariantIds = selectedVariantIds.includes(id)
      ? selectedVariantIds.filter((v) => v !== id)
      : [...selectedVariantIds, id];
  }

  let creating = $state(false);

  async function submit(e?: Event) {
    e?.preventDefault();
    if (!canCreate || !selectedPack || creating) return;
    creating = true;
    try {
      const trackerName = resolveTrackerName(name, selectedPack.name);
      const trackerId = await createTracker(selectedPackId, trackerName, isKanban ? [] : selectedVariantIds);
      onCreated(trackerId);
    } finally {
      creating = false;
    }
  }
</script>

<DialogShell labelledBy="new-tracker-title" width={560} {onClose}>
<h2 id="new-tracker-title">New tracker</h2>
<form onsubmit={submit}>
  <label>
    Name
    <input bind:value={name} placeholder="Defaults to the pack name" />
  </label>
  <label>
    Pack
    <select bind:value={selectedPackId} onchange={onPackChange} required>
      <option value="" disabled selected>Choose a pack</option>
      {#each groups as group (group.game)}
        <optgroup label={group.game}>
          {#each group.packs as pack (pack.id)}
            <option value={pack.id}>{pack.name}</option>
          {/each}
        </optgroup>
      {/each}
    </select>
  </label>
  {#if packsLoaded && packs.length === 0}
    <p class="empty">No packs yet. Add one on the <a href="/packs">Packs page</a>.</p>
  {/if}
  {#if !isKanban && variants.length > 0}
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
</form>
{#snippet footer()}
  <button type="button" onclick={onClose}>Cancel</button>
  <button type="button" class="primary" disabled={!canCreate || creating} onclick={() => submit()}>
    Create tracker
  </button>
{/snippet}
</DialogShell>

<style>
  form {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 16px;
  }
  form > label {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--hm-text-muted);
  }
  form > label :global(input),
  form > label :global(select) {
    width: 100%;
    font-size: 14px;
    font-weight: 400;
    letter-spacing: normal;
    text-transform: none;
    color: var(--hm-text);
  }
  .empty {
    margin: 0;
    font-size: 14px;
    color: var(--hm-text-muted);
  }
  fieldset {
    width: 100%;
    margin: 0;
    padding: 12px 16px 16px;
    border: 1px solid var(--hm-line);
    border-radius: 12px;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
  }
  legend {
    padding: 0 6px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--hm-text-muted);
  }
  fieldset label {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    cursor: pointer;
  }
</style>
