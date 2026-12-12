<script lang="ts">
  import { bannerLink, type MissingBanner } from "$lib/missingPacks";

  let { banner, onAction }: { banner: MissingBanner; onAction: () => void } = $props();

  let count = $derived(banner.trackerIds.length);
  let seePacks = $derived(banner.action.kind === "seePacks");
  let fileName = $derived(banner.action.kind === "seePacks" ? banner.action.fileName : null);
</script>

<div class="banner" role="status">
  <svg aria-hidden="true" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 9v4M12 17h.01M10.3 3.9 2.4 18a2 2 0 0 0 1.7 3h15.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"></path></svg>
  <div class="text">
    {#if seePacks}
      <span class="title">
        {fileName === null ? "A pack file couldn't load" : `${banner.packId} couldn't load (${fileName})`}
      </span>
    {:else}
      <span class="title">
        {count} {count === 1 ? "tracker needs" : "trackers need"} the pack {banner.packId}
      </span>
    {/if}
    <span class="sub">
      Their progress is saved. Add the pack again (any version with the same id) and they open as before.
    </span>
  </div>
  <button type="button" class="primary" onclick={onAction}>{bannerLink(banner.action).label}</button>
</div>

<style>
  .banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px 18px;
    padding: 16px 18px;
    width: 100%;
    box-sizing: border-box;
    border-radius: 14px;
    background: rgba(233, 185, 99, 0.07);
    border: 1px solid rgba(233, 185, 99, 0.32);
    color: #e9b963;
  }
  .text {
    flex: 1 1 360px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .primary {
    background: var(--hm-accent);
    border-color: var(--hm-accent);
    color: var(--hm-on-accent);
    font-weight: 600;
  }
  .title {
    font-weight: 600;
    color: var(--hm-text);
  }
  .sub {
    font-size: 13px;
    color: var(--hm-text-muted);
    line-height: 1.45;
  }
</style>
