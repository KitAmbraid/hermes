<script lang="ts">
  import type { Problem } from "../types";
  import { problemsAsText } from "../problemsText";
  import ProblemList from "./ProblemList.svelte";
  import DialogShell from "./DialogShell.svelte";

  let {
    fileName,
    problems,
    onClose,
    onChooseAnother,
  }: {
    fileName: string;
    problems: Problem[];
    onClose: () => void;
    onChooseAnother: () => void;
  } = $props();

  let copied = $state(false);

  async function copy() {
    await navigator.clipboard.writeText(problemsAsText(fileName, problems));
    copied = true;
  }
</script>

<DialogShell labelledBy="add-error-title" role="alertdialog" {onClose}>
  <div class="head">
    <h2 id="add-error-title">This file isn't a pack Hermes can read</h2>
    <p class="lead">Nothing was installed. Fix the file and try again.</p>
  </div>
  <span class="mono file">{fileName}</span>
  <div class="problems"><ProblemList {problems} /></div>
  {#snippet footer()}
    <button type="button" onclick={copy}>{copied ? "Copied" : "Copy details"}</button>
    <button type="button" onclick={onClose}>Close</button>
    <button type="button" class="primary" onclick={onChooseAnother}>Choose another file</button>
  {/snippet}
</DialogShell>

<style>
  .head {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .file {
    word-break: break-all;
  }
  .problems {
    max-height: 320px;
    overflow-y: auto;
  }
</style>
