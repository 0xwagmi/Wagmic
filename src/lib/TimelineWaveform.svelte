<script context="module" lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  // Deduplicate pending work and avoid starting a decoder per visible clip.
  const cache = new Map<string, Promise<number[]>>();
  let queue = Promise.resolve();
  function load(path: string) {
    const hit = cache.get(path);
    if (hit) return hit;
    const job = queue.then(() => invoke<number[]>("timeline_peaks", { path }));
    queue = job.then(() => {}, () => { cache.delete(path); });
    cache.set(path, job);
    if (cache.size > 128) cache.delete(cache.keys().next().value!);
    return job;
  }

  // Combine adjacent peaks at low zoom instead of losing short transients.
  function envelope(peaks: number[], bars: number) {
    const count = Math.min(peaks.length, bars);
    const step = peaks.length / count;
    let d = "";
    for (let i = 0; i < count; i++) {
      let peak = 0;
      for (let j = Math.floor(i * step); j < Math.floor((i + 1) * step); j++) {
        peak = Math.max(peak, peaks[j]);
      }
      const h = Math.max(0.025, Math.sqrt(peak / 255));
      d += `M${i + .5} ${-h}V${h}`;
    }
    return { d, count };
  }
</script>

<script lang="ts">
  export let path: string;
  export let width: number;
  export let from: number;
  export let to: number;
  $: job = load(path);
  $: bars = Math.max(1, Math.min(2048, Math.floor(width / 3)));
</script>

{#await job}
  <span>Loading waveform…</span>
{:then peaks}
  {#if peaks.length}
    {@const wave = envelope(peaks.slice(Math.floor(from*peaks.length), Math.ceil(to*peaks.length)), bars)}
    <svg viewBox="0 -1 {wave.count} 2" preserveAspectRatio="none" aria-hidden="true">
      <path d={wave.d} stroke="currentColor" stroke-width=".73" />
    </svg>
  {/if}
{:catch}
  <span>Waveform unavailable</span>
{/await}

<style>
  svg { display: block; width: 100%; height: 100%; }
  span { font-size: 10px; opacity: .8; white-space: nowrap; }
</style>
