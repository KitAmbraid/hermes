<script lang="ts">
  import type { DownloadEvent, Update } from "@tauri-apps/plugin-updater";
  import { relaunch } from "@tauri-apps/plugin-process";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { SELF_UPDATING, releaseUrl, renderNotes } from "../updateCheck";
  import DialogShell from "./DialogShell.svelte";

  let { update, kind, onClose }: { update: Update; kind: string; onClose: () => void } = $props();

  let busy = $state(false);
  let error = $state<string | null>(null);
  let total = $state<number | undefined>(undefined);
  let received = $state(0);

  const canInstall = $derived(SELF_UPDATING.includes(kind));
  const notes = $derived(update.body?.trim() ? renderNotes(update.body) : "");
  const percent = $derived(total ? Math.min(100, Math.round((received / total) * 100)) : undefined);

  function close() {
    if (!busy) onClose();
  }

  function openRelease() {
    openUrl(releaseUrl(update.version));
  }

  function onNotesClick(e: MouseEvent) {
    const link = (e.target as Element).closest("a");
    if (!link) return;
    e.preventDefault();
    const href = link.getAttribute("href") ?? "";
    if (/^https?:\/\//i.test(href)) openUrl(href);
  }

  function onProgress(event: DownloadEvent) {
    if (event.event === "Started") total = event.data.contentLength;
    else if (event.event === "Progress") received += event.data.chunkLength;
  }

  async function install() {
    if (busy) return;
    busy = true;
    error = null;
    received = 0;
    total = undefined;
    try {
      await update.downloadAndInstall(onProgress);
      await relaunch();
    } catch (e) {
      error = typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
      busy = false;
    }
  }
</script>

<DialogShell labelledBy="update-title" width={560} onClose={close}>
  <p class="kicker">Update available</p>
  <h2 id="update-title">Hermes {update.version}</h2>
  <p class="lead">Hermes {update.version} is out (you have {update.currentVersion}).</p>

  {#if notes}
    <!-- Rendered by renderNotes, which escapes raw HTML. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="notes" onclick={onNotesClick}>{@html notes}</div>
  {/if}

  <button class="link" type="button" onclick={openRelease}>Full release notes ↗</button>

  {#if busy}
    <div
      class="progress"
      role="progressbar"
      aria-label="Downloading update"
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={percent}
    >
      <div class="fill" class:indeterminate={percent === undefined} style:width="{percent ?? 100}%"></div>
    </div>
  {/if}

  {#if error}
    <p class="error" role="alert">The update failed: {error}</p>
  {/if}

  {#snippet footer()}
    <button type="button" onclick={close} disabled={busy}>Later</button>
    {#if canInstall}
      <button type="button" class="primary" onclick={install} disabled={busy}>Update & restart</button>
    {:else}
      <button type="button" class="primary" onclick={openRelease}>Download</button>
    {/if}
  {/snippet}
</DialogShell>

<style>
  .notes {
    max-height: 280px;
    overflow-y: auto;
    padding: 12px 16px;
    border: 1px solid var(--hm-line);
    border-radius: var(--hm-radius);
    background: var(--hm-raised);
    line-height: 1.5;
  }
  .notes :global(h1),
  .notes :global(h2),
  .notes :global(h3),
  .notes :global(h4) {
    margin: 12px 0 4px;
    font-size: 14px;
    font-weight: 600;
  }
  .notes :global(:first-child) {
    margin-top: 0;
  }
  .notes :global(ul) {
    margin: 4px 0;
    padding-left: 20px;
  }
  .notes :global(p) {
    margin: 4px 0;
  }
  .notes :global(a) {
    color: var(--hm-accent);
  }
  .link {
    all: unset;
    cursor: pointer;
    align-self: flex-start;
    color: var(--hm-accent);
    font-size: 14px;
  }
  .link:hover {
    text-decoration: underline;
  }
  .link:focus-visible {
    outline: 2px solid var(--hm-accent);
    outline-offset: 2px;
  }
  .progress {
    height: 6px;
    border-radius: 3px;
    background: var(--hm-raised);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--hm-accent);
    transition: width 0.2s;
  }
  .fill.indeterminate {
    opacity: 0.5;
  }
  .error {
    margin: 0;
    color: var(--hm-danger);
  }
</style>
