<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  export let voice: boolean;
  export let playing: boolean;
  let wake: (() => void) | undefined;
  $: if (voice || playing) wake?.();
  const empty = () => Array<number>(22).fill(0);
  let input = empty();
  let output = empty();
  function append(samples: number[], peak: number) {
    // Map -48 dBFS to silence. Each column holds one real peak interval.
    const height = Math.min(1, Math.max(0, 1 + 20 * Math.log10(peak || 0.00001) / 48));
    return [...samples.slice(1), height];
  }
  $: if (!voice) input = empty();
  onMount(() => {
    let ended = false;
    let timer: ReturnType<typeof setTimeout>;
    let pending = false;
    async function sample() {
      if (ended || pending || document.hidden) return;
      pending = true;
      try {
        const [mic, mix] = await invoke<[number, number]>("audio_peaks");
        if (ended) return;
        if (voice && (mic || input.some(Boolean))) input = append(input, mic);
        if (mix || output.some(Boolean)) output = append(output, mix);
        // Keep polling slowly for sounds started outside the player.
        const live = voice || playing || output.some(Boolean);
        timer = setTimeout(sample, live ? 60 : 350);
      } catch {
        if (!ended) timer = setTimeout(sample, 1000);
      } finally {
        pending = false;
      }
    }
    function resume() {
      clearTimeout(timer);
      if (!document.hidden) void sample();
    }
    document.addEventListener("visibilitychange", resume);
    wake = resume;
    void sample();
    return () => {
      ended = true;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", resume);
    };
  });
</script>

<div class="meters">
  {#each [{name: "Mic", data: input}, {name: "Out", data: output}] as meter}
    <div class:mic={meter.name === "Mic"} title={meter.name === "Mic" ? "Your microphone after gain" : "Outgoing mix sent to the call"}>
      {meter.name}
      <svg viewBox="0 0 66 14" width="66" height="14" aria-hidden="true">
        {#each meter.data as h, i}
          <rect x={3*i} y={6 - 6*h} width="2" height={2 + 12*h} rx="1" opacity={h ? 1 : 0.23} />
        {/each}
      </svg>
    </div>
  {/each}
</div>

<style>
  .meters { display: grid; gap: 1px; font-size: 9px; font-weight: 600; letter-spacing: .04em; text-transform: uppercase; color: var(--text-3); }
  .meters > div { display: flex; align-items: center; justify-content: space-between; gap: 5px; }
  svg { fill: var(--accent); }
  .mic svg { fill: #65d6af; }
  .meters:hover { color: var(--text); }
</style>
