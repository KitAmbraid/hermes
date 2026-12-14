<script lang="ts">
  // A small completion ring: mint arc, the percent inside, a tick when done.
  let { percent }: { percent: number | null } = $props();

  const size = 28;
  const stroke = 3;
  const radius = (size - stroke) / 2;
  const circumference = 2 * Math.PI * radius;

  const value = $derived(Math.round(Math.min(100, Math.max(0, percent ?? 0))));
  const complete = $derived(value === 100);
  const dash = $derived((value / 100) * circumference);
</script>

<svg
  class="ring"
  class:complete
  role="img"
  aria-label="{value} percent done"
  data-complete={complete ? "true" : undefined}
  width={size}
  height={size}
  viewBox="0 0 {size} {size}"
>
  <circle class="track" cx={size / 2} cy={size / 2} r={radius} stroke-width={stroke} />
  {#if value > 0}
    <circle
      class="arc"
      cx={size / 2}
      cy={size / 2}
      r={radius}
      stroke-width={stroke}
      stroke-dasharray="{dash} {circumference}"
      transform="rotate(-90 {size / 2} {size / 2})"
    />
  {/if}
  {#if complete}
    <path class="tick" d="M9 14.5l3.2 3.2L19 11" aria-hidden="true" />
  {:else}
    <text class="label" x="50%" y="50%" aria-hidden="true">{value}</text>
  {/if}
</svg>

<style>
  .ring {
    flex: none;
    display: block;
  }

  circle {
    fill: none;
  }

  .track {
    stroke: var(--hm-line-strong);
  }

  .arc {
    stroke: var(--hm-accent);
    stroke-linecap: round;
  }

  .complete .arc {
    stroke-linecap: butt;
  }

  .complete .track {
    fill: var(--hm-accent);
    stroke: var(--hm-accent);
  }

  .tick {
    fill: none;
    stroke: var(--hm-on-accent);
    stroke-width: 2.2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .label {
    fill: var(--hm-text-muted);
    font: 600 9px/1 var(--hm-font);
    text-anchor: middle;
    dominant-baseline: central;
  }
</style>
