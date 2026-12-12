<script lang="ts">
  let { onChoose, disabled = false }: { onChoose: () => void; disabled?: boolean } = $props();
</script>

<button type="button" class="drop" {disabled} onclick={onChoose}>
  <svg aria-hidden="true" width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"
    ><path d="M12 15V4M7 9l5-5 5 5M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3" /></svg
  >
  <span class="lead">Drop a pack file here, or <span class="link">choose a file</span></span>
  <span class="hint">.yaml or .yml · it's checked before anything is installed</span>
</button>

<style>
  .drop {
    all: unset;
    cursor: pointer;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 32px 24px;
    border-radius: var(--hm-radius-lg);
    border: 1.5px dashed var(--hm-line-strong);
    color: var(--hm-text-dim);
    text-align: center;
  }
  .drop:hover:not(:disabled) {
    border-color: var(--hm-line-hover);
  }
  .drop:disabled {
    cursor: default;
    opacity: 0.6;
  }
  .lead {
    color: var(--hm-text);
    font-weight: 500;
  }
  .link {
    color: var(--hm-accent);
  }
  .hint {
    font-size: 13px;
    color: var(--hm-text-muted);
  }
</style>
