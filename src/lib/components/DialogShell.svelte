<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    labelledBy,
    role = "dialog",
    width = 620,
    onClose,
    children,
    footer,
  }: {
    labelledBy: string;
    role?: "dialog" | "alertdialog";
    width?: number;
    onClose: () => void;
    children: Snippet;
    footer: Snippet;
  } = $props();

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="backdrop">
  <section {role} aria-modal="true" aria-labelledby={labelledBy} style:width="{width}px">
    <div class="body">{@render children()}</div>
    <div class="footer">{@render footer()}</div>
  </section>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    padding: 24px;
    background: rgba(5, 7, 10, 0.72);
  }
  section {
    max-width: 100%;
    max-height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--hm-surface);
    border: 1px solid var(--hm-line-strong);
    border-radius: 18px;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.55);
  }
  .body {
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    overflow-y: auto;
  }
  .footer {
    padding: 16px 24px;
    border-top: 1px solid var(--hm-line);
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .footer :global(button) {
    all: unset;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    min-height: 40px;
    padding: 0 16px;
    border-radius: var(--hm-radius);
    background: var(--hm-raised);
    border: 1px solid var(--hm-line);
    font-weight: 500;
  }
  .footer :global(button:hover:not(:disabled)) {
    background: var(--hm-raised-hover);
  }
  .footer :global(button:disabled) {
    cursor: default;
    opacity: 0.5;
  }
  .footer :global(button.primary) {
    background: var(--hm-accent);
    border-color: var(--hm-accent);
    color: var(--hm-on-accent);
    font-weight: 600;
  }
  .footer :global(button.danger) {
    background: var(--hm-danger);
    border-color: var(--hm-danger);
    color: var(--hm-on-accent);
    font-weight: 600;
  }
  /* Must out-rank the generic hover rule above, or coloured buttons turn grey on hover. */
  .footer :global(button.primary:hover:not(:disabled)) {
    background: color-mix(in srgb, var(--hm-accent) 85%, white);
    border-color: transparent;
  }
  .footer :global(button.danger:hover:not(:disabled)) {
    background: color-mix(in srgb, var(--hm-danger) 85%, white);
    border-color: transparent;
  }
  .footer :global(button:focus-visible) {
    outline: 2px solid var(--hm-accent);
    outline-offset: 2px;
  }
  .body :global(.kicker) {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--hm-text-muted);
  }
  .body :global(h2) {
    margin: 0;
    font: 600 24px/1.2 var(--hm-font-display);
  }
  .body :global(.lead) {
    margin: 0;
    color: var(--hm-text-muted);
    line-height: 1.5;
  }
  .body :global(.note) {
    margin: 0;
    color: var(--hm-text-dim);
    font-size: 13px;
    line-height: 1.5;
  }
  .body :global(.mono) {
    font: 12px/1.4 ui-monospace, "JetBrains Mono", monospace;
    color: var(--hm-text-dim);
  }
</style>
