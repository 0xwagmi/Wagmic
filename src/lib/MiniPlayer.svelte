<script lang="ts">
  import { Music, Headphones, Repeat, Pause, Play, SkipBack, SkipForward, Square, Volume2, ChevronDown } from "$lib/icons";

  type Voice = { id: number; label: string; route: string; looped: boolean; progress: number; gain: number };
  export let track: { title: string; artist: string; artwork: string | null; duration: number } | null;
  export let source: string;
  export let voice: Voice | undefined;
  export let effects: Voice[];
  export let paused: boolean;
  export let onOpen: () => void;
  export let onPrev: (() => void) | null;
  export let onNext: (() => void) | null;
  export let onToggle: () => void;
  export let onStop: () => void;
  export let onSeek: (position: number) => void;
  export let seekVoice: (id: number, position: number) => void;
  export let setVoiceGain: (id: number, gain: number) => void;
  export let stopVoice: (id: number) => void;

  let mixer: HTMLDivElement;
  let trigger: HTMLButtonElement;
  let open = false;
  $: if (!effects.length) open = false;
  function outside(e: Event) {
    if (open && !mixer?.contains(e.target as Node)) open = false;
  }
  function escape(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
      open = false;
      trigger?.focus();
    }
  }
  // Keep the filled portion under the thumb between engine snapshots.
  function readSlider(input: HTMLInputElement) {
    input.style.setProperty("--fill", input.valueAsNumber * 100 + "%");
    return input.valueAsNumber;
  }
  function clock(seconds: number) {
    const s = Math.floor(seconds);
    return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
  }
</script>

<svelte:window onpointerdown={outside} onfocusin={outside} onkeydown={escape} />

{#if track || effects.length}
  <div class="dock" class:compact={!track}>
    {#if track}
      <button class="identity" onclick={onOpen} title={"Show in " + source}>
        <span class="cover">
          <Music size={19} />
          {#key track.artwork}
            {#if track.artwork}<img src={track.artwork} alt="" onerror={(e) => (e.currentTarget as HTMLImageElement).hidden = true} />{/if}
          {/key}
        </span>
        <span class="details">
          <strong>{track.title}</strong>
          <small>{voice ? track.artist || source : "Loading…"}</small>
        </span>
      </button>
      <div class="transport">
        <div class="keys">
          <button title="Previous" disabled={!onPrev} onclick={() => onPrev?.()}><SkipBack size={15} /></button>
          <button class="primary" title={paused ? "Resume" : "Pause"} disabled={!voice} onclick={onToggle}>
            {#if paused}<Play size={15} fill="currentColor" />{:else}<Pause size={15} fill="currentColor" />{/if}
          </button>
          <button title="Next" disabled={!onNext} onclick={() => onNext?.()}><SkipForward size={15} /></button>
          <button class="stop" title="Stop music" onclick={onStop}><Square size={11} fill="currentColor" /></button>
        </div>
        <div class="progress">
          <span>{clock((voice?.progress ?? 0) * track.duration)}</span>
          <input type="range" aria-label="Seek music" min="0" max="1" step="0.001" disabled={!voice}
            style:--fill={(voice?.progress ?? 0) * 100 + "%"} value={voice?.progress ?? 0} oninput={(e) => onSeek(readSlider(e.currentTarget))} />
          <span>{track.duration ? clock(track.duration) : "–:––"}</span>
        </div>
      </div>
      <label class="volume">
        <Volume2 size={14} />
        <input type="range" aria-label="Music volume" min="0" max="1" step="0.01" disabled={!voice}
          style:--fill={(voice?.gain ?? 1) * 100 + "%"} value={voice?.gain ?? 1} oninput={(e) => voice && setVoiceGain(voice.id, readSlider(e.currentTarget))} />
      </label>
    {/if}
    {#if effects.length}
      <div class="mixer" bind:this={mixer}>
        <button class="trigger" bind:this={trigger} aria-expanded={open} onclick={() => open = !open}>
          <span class="wave" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>
          {track ? "Mixer · " + effects.length : effects.length + (effects.length === 1 ? " active sound" : " active sounds")}
          <span class:up={!open}><ChevronDown size={14} /></span>
        </button>
        {#if !track}
          <button class="stop" title="Stop sound effects" onclick={() => effects.forEach(v => stopVoice(v.id))}>
            <Square size={11} fill="currentColor" />
          </button>
        {/if}
        {#if open}
          <section aria-label="Sound mixer">
            <header>Active sounds <button onclick={() => effects.forEach(v => stopVoice(v.id))}>Stop effects</button></header>
            {#each effects as v (v.id)}
              <div class="sound">
                <div class="line">
                  {#if v.route === "monitor"}<Headphones size={14} />{:else if v.looped}<Repeat size={14} />{:else}<Music size={14} />{/if}
                  <strong title={v.label}>{v.label}</strong>
                  <button class="stop" title={"Stop " + v.label} onclick={() => stopVoice(v.id)}><Square size={11} fill="currentColor" /></button>
                </div>
                <div class="line">
                  <input type="range" aria-label={"Seek " + v.label} min="0" max="1" step="0.001"
                    style:--fill={(v.progress) * 100 + "%"} value={v.progress} oninput={(e) => seekVoice(v.id, readSlider(e.currentTarget))} />
                  <Volume2 size={13} />
                  <input type="range" class="gain" aria-label={"Volume " + v.label} min="0" max="1" step="0.01"
                    style:--fill={(v.gain) * 100 + "%"} value={v.gain} oninput={(e) => setVoiceGain(v.id, readSlider(e.currentTarget))} />
                </div>
              </div>
            {/each}
          </section>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .dock, section {
    background: linear-gradient(165deg, #ffffff0e, transparent 65%), rgb(12 12 15 / .97);
    border: 1px solid #ffffff20;
    box-shadow: inset 0 1px #ffffff0a, 0 10px 34px #0007;
    backdrop-filter: blur(28px) saturate(150%);
    border-radius: 18px;
    color: var(--text);
    font-size: 12px;
  }
  .dock, .line, .keys, .progress, .volume, .mixer, button, header { display: flex; align-items: center; }
  .dock { position: relative; z-index: 21; flex: none; gap: 16px; padding: 9px 14px; margin: 6px 12px 12px; }
  .compact { align-self: flex-end; border-radius: 30px; padding: 4px 7px; }
  button {
    border: none; background: transparent; color: inherit; font: inherit; padding: 0 8px;
    height: 31px; justify-content: center; cursor: pointer; border-radius: 10px;
  }
  button:hover { background: #ffffff10; }
  button:disabled { opacity: .35; cursor: default; }
  .stop:hover, header button { color: #ff989f; }
  .identity { flex: 0 1 25%; height: 50px; min-width: 0; justify-content: start; text-align: left; gap: 11px; padding: 3px; }
  .cover { flex: none; position: relative; display: grid; place-items: center; background: #ffffff0e; color: var(--accent); width: 44px; height: 44px; border-radius: 10px; overflow: hidden; }
  img { position: absolute; width: 100%; height: 100%; object-fit: cover; }
  .details, strong, small { display: block; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  strong { font-weight: 600; font-size: 13px; }
  small { margin-top: 3px; font-size: 11px; color: #aaaaaf; }
  .transport { flex: 1; min-width: 140px; }
  .keys { justify-content: center; gap: 4px; }
  .primary { background: #fafafa; color: #101014; border-radius: 50%; width: 32px; height: 32px; }
  .primary:hover { background: #ddd; }
  .progress, .volume, .line { gap: 9px; color: #bcbcc4; }
  .progress { font-size: 11px; font-variant-numeric: tabular-nums; max-width: 620px; margin: 3px auto 0; }
  input[type=range] { flex: 1; width: 0; min-width: 0; margin: 0; height: 16px; cursor: pointer; accent-color: var(--accent); }
  input[type=range] {
    appearance: none;
    background: linear-gradient(to right, var(--accent) var(--fill), #ffffff25 var(--fill)) center / 100% 4px no-repeat;
  }
  input[type=range]::-webkit-slider-thumb {
    appearance: none;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #f7f7fa;
    box-shadow: 0 1px 4px #0008;
  }
  input[type=range]:hover::-webkit-slider-thumb { transform: scale(1.2); }
  .volume { width: clamp(80px, 11vw, 140px); }
  .mixer { position: relative; }
  .trigger { gap: 8px; white-space: nowrap; border-radius: 24px; background: #ffffff0a; padding: 0 12px; }
  .compact .trigger { background: transparent; }
  .trigger:hover, .trigger[aria-expanded=true] { background: #ffffff14; }
  .trigger span { display: flex; align-items: center; }
  .up { transform: rotate(180deg); }
  .wave { gap: 2px; }
  i { width: 2px; height: 5px; background: var(--accent); border-radius: 2px; }
  i:nth-child(2) { height: 12px; } i:nth-child(3) { height: 8px; } i:nth-child(4) { height: 15px; }
  section { position: absolute; bottom: calc(100% + 18px); right: 0; width: min(340px, 85vw); max-height: 55vh; overflow: auto; padding: 0 14px 7px; }
  header { justify-content: space-between; padding: 8px 0; font-weight: 600; }
  .sound { border-top: 1px solid #ffffff12; padding: 6px 0 10px; }
  .line strong { flex: 1; font-size: 12px; color: var(--text); }
  .line input.gain { flex: 0 0 75px; }
  @media (max-width: 760px) {
    .dock { gap: 7px; padding-inline: 7px; }
    .cover { display: none; }
    .volume { width: 65px; }
    .trigger { padding: 0 7px; gap: 4px; }
  }
  @media (max-width: 560px) {
    .dock:not(.compact) { flex-wrap: wrap; }
    .transport { order: 4; flex-basis: 100%; }
    .identity { flex: 1; height: 34px; }
  }
</style>
