<script lang="ts">
  import PaneDivider from "$lib/PaneDivider.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { Play, Pause, Square, Repeat, Plus, X, Music, Search, SkipBack, Trash2 } from "$lib/icons";

  import { Download } from "$lib/icons";
  import Undo from "lucide-svelte/icons/undo-2";
  import Redo from "lucide-svelte/icons/redo-2";
  import Magnet from "lucide-svelte/icons/magnet";
  import Minus from "lucide-svelte/icons/minus";
  import Copy from "lucide-svelte/icons/copy";
  import Waveform from "./TimelineWaveform.svelte";

  type Sound = {
    id: string;
    path: string;
    name: string;
    title: string | null;
    artist: string | null;
    duration_secs: number | null;
  };
  type Clip = {
    id: string;
    path: string;
    name: string;
    track: number;
    start: number;
    dur: number;
    gain: number;
    offset: number;
    source: number;
    fadeIn: number;
    fadeOut: number;
  };
  type Status = { playing: boolean; position: number; length: number };

  export let sounds: Sound[] = [];
  export let storageKey = "sb.timeline";

  const TRACKS = 6;
  const SNAP = 0.1; // seconds
  const MIN_LEN = 1; // seconds of empty timeline to keep usable
  const LS = storageKey;
  const MIN_PPS = 0.05; // allow Fit for long recordings
  const MAX_PPS = 400;

  const clampPps = (v: number) => Math.min(MAX_PPS, Math.max(MIN_PPS, v));
  // The zoom slider is logarithmic: low end (whole songs) gets as much travel
  // as the high end (millisecond nudging), otherwise it is unusable.
  const ppsFromSlider = (v: number) => clampPps(MIN_PPS * Math.pow(MAX_PPS / MIN_PPS, v / 1000));
  const sliderFromPps = (p: number) => (1000 * Math.log(p / MIN_PPS)) / Math.log(MAX_PPS / MIN_PPS);

  const HEADER = 140;
  const ROW = 70;
  const RULER = 32;
  const colors = ["#b397ff", "#75b8ff", "#63d8bc", "#f0b46a", "#f68fb5", "#9faaff"];
  const label = (s: Sound) => s.title || s.name;
  const duration = (s: Sound) => Math.max(.001, s.duration_secs || 1);
  const fmt = (t: number, precise = false) => {
    const ms = Math.round(t * 1000);
    return String(Math.floor(ms / 60000)).padStart(2, "0") + ":" +
      String(Math.floor(ms / 1000) % 60).padStart(2, "0") +
      (precise ? "." + String(ms % 1000).padStart(3, "0") : "");
  };

  let clips: Clip[] = [];
  let names = Array.from({length: TRACKS}, (_, i) => "Track " + (i + 1));
  type Mix = {mute:boolean; solo:boolean; volume:number};
  let mix: Mix[] = names.map(() => ({mute:false, solo:false, volume:1}));
  let exporting = false;
  $: active = clips.find(c => c.id === selected);
  $: solo = mix.some(m => m.solo);
  let looped = false;
  let magnetic = true;
  let pps = 40;
  let nextId = 1;
  let position = 0;
  export let playing = false;
  let selected = "";
  let search = "";
  let lane: HTMLDivElement;
  let width = 900;
  let scroll = 0;
  let toast = "";
  let timer: ReturnType<typeof setTimeout>;
  let context: {x: number; y: number; id: string} | null = null;

  function filter(list: Sound[], query: string) {
    const seen = new Set<string>();
    const q = query.trim().toLowerCase();
    return list.filter(s => {
      if (seen.has(s.path) || !label(s).toLowerCase().includes(q)) return false;
      seen.add(s.path);
      return true;
    }).slice(0, 200);
  }
  $: filtered = filter(sounds, search);
  $: end = clips.reduce((max, c) => Math.max(max, c.start + c.dur), 0);
  $: visible = Math.max(1, width - HEADER);
  $: span = Math.max(visible, (Math.max(end, position) + 2) * pps);
  $: major = [0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1200].find(t => t * pps >= 62) ?? 1800;
  $: ticks = Array.from({length: Math.ceil(visible / (major * pps)) + 2},
    (_, i) => (Math.floor(scroll / (major * pps)) + i) * major);

  function flash(message: string) {
    toast = message;
    clearTimeout(timer);
    timer = setTimeout(() => toast = "", 3000);
  }

  function load() {
    try {
      const data = JSON.parse(localStorage.getItem(LS) || "{}");
      if (Array.isArray(data.clips)) {
        clips = data.clips.map((c: Clip) => ({ ...c, offset:c.offset ?? 0, source:c.source ?? c.dur, fadeIn:c.fadeIn ?? 0, fadeOut:c.fadeOut ?? 0, gain:c.gain ?? 1 }));
        nextId = clips.reduce((m, c) => Math.max(m, Number(c.id) || 0), 0) + 1;
      }
      if (Array.isArray(data.names)) names = names.map((n,i) => data.names[i] || n);
      if (Array.isArray(data.mix)) mix = mix.map((m,i) => ({...m,...data.mix[i]}));
      looped = data.looped === true;
      magnetic = data.magnetic !== false;
      if (typeof data.pps === "number") pps = clampPps(data.pps);
    } catch { flash("Could not load this arrangement"); }
  }

  function save() {
    try {
      localStorage.setItem(LS, JSON.stringify({ clips, looped, pps, names, mix, magnetic }));
    } catch { flash("Could not save this arrangement"); }
  }

  // Immutable clip arrays make each gesture one reversible edit.
  type Snapshot = { clips: Clip[]; selected: string; names: string[]; mix: Mix[] };
  let past: Snapshot[] = [];
  let future: Snapshot[] = [];
  const snapshot = () => ({ clips, selected, names, mix });
  function remember(before: Snapshot) {
    past = [...past.slice(-79), before];
    future = [];
    save();
  }
  function restore(redo = false) {
    const previous = redo ? future.at(-1) : past.at(-1);
    if (!previous) return;
    if (redo) {
      past = [...past, snapshot()];
      future = future.slice(0, -1);
    } else {
      future = [...future, snapshot()];
      past = past.slice(0, -1);
    }
    const old = clips;
    const changedMix = mix !== previous.mix;
    ({ clips, selected, names, mix } = previous);
    if (changedMix && playing && clips.length) play();
    else sync(old);
    save();
  }

  function rename(i: number, value: string) {
    const name = value.trim() || "Track " + (i + 1);
    if (name === names[i]) return;
    const before = snapshot();
    names = names.map((n,j) => i === j ? name : n);
    remember(before);
  }

  function insert(clip: Clip) {
    const before = snapshot();
    clips = [...clips, clip];
    selected = clip.id;
    remember(before);
    sync(before.clips);
  }
  function add(s: Sound, at = position, track?: number) {
    const start = snap(at);
    const dur = duration(s);
    const free = names.findIndex((_, i) => !clips.some(c =>
      c.track === i && start < c.start + c.dur && c.start < start + dur));
    insert({ id: String(nextId++), path: s.path, name: label(s), gain: 1,
      start, dur, source:dur, offset:0, fadeIn:0, fadeOut:0, track: track ?? Math.max(0, free) });
  }
  function duplicate(id: string) {
    const c = clips.find(c => c.id === id);
    if (!c) return;
    insert({ ...c, id: String(nextId++), start: c.start + c.dur });
  }
  function remove(id?: string) {
    const before = snapshot();
    clips = id ? clips.filter(c => c.id !== id) : [];
    selected = "";
    remember(before);
    sync(before.clips);
    if (!id) flash("Arrangement cleared · Undo to restore");
  }
  const snap = (t: number) => Math.max(0, Math.round((magnetic ? Math.round(t / SNAP) * SNAP : t) * 1000) / 1000);

  // Serialize native transport changes. Ignore status replies for a previous run.
  let commands = Promise.resolve();
  let generation = 0;
  let poll: ReturnType<typeof setInterval>;
  let polling = false;
  let disposed = false;
  function payload(c: Clip) {
    const {id, path, start, track} = c;
    const m = mix[track];
    const silent = m.mute || (mix.some(t => t.solo) && !m.solo);
    return {id, path, start, track, gain:silent ? 0 : c.gain*m.volume,
      edit:{offset:c.offset,length:c.dur,fade_in:c.fadeIn,fade_out:c.fadeOut}};
  }
  function adjust(i:number, patch:Partial<Mix>) {
    const before = snapshot();
    mix = mix.map((m,j) => j === i ? {...m,...patch} : m);
    remember(before);
    if (playing) play();
  }
  function changeClip(c:Clip, patch:Partial<Clip>) {
    const before = snapshot();
    clips = clips.map(item => item === c ? {...c,...patch} : item);
    remember(before);
    sync(before.clips);
  }
  function fade(c:Clip, side:"fadeIn"|"fadeOut", input:HTMLInputElement) {
    const seconds = Math.max(0, Math.min(c.dur, input.valueAsNumber || 0));
    input.value = String(seconds);
    if (seconds !== c[side]) changeClip(c,{[side]:seconds});
  }
  async function exportWav() {
    if (exporting) return;
    const arrangement = clips.map(payload);
    if (!arrangement.some(c => c.gain > 0)) return flash("Unmute a clip or raise its volume first");
    exporting = true;
    try {
      if (await invoke<boolean>("timeline_export", {clips:arrangement})) flash("WAV exported");
    } catch(e) { flash(String(e)); }
    finally { exporting = false; }
  }
  function send(command: string, args: Record<string, unknown> = {}) {
    const run = generation;
    commands = commands.then(async () => {
      if (command !== "timeline_stop" && (run !== generation || disposed)) return;
      await invoke(command, args);
    }).catch(e => {
      if (run !== generation || disposed) return;
      flash(String(e));
      if (command === "timeline_play") playing = false;
    });
  }
  function sync(old: Clip[]) {
    if (!clips.length) { stop(); return; }
    if (!playing) return;
    // A running voice has its own decoder and envelope. Restart from the
    // playhead for changed edits; additions and removals stay incremental.
    if (clips.some(c => old.some(o => o.id === c.id && o !== c))) {
      play();
      return;
    }
    for (const c of old) {
      if (!clips.some(n => n.id === c.id)) send("timeline_remove_clip", {id: c.id});
    }
    for (const c of clips) {
      if (!old.includes(c)) send("timeline_add_clip", {clip: payload(c)});
    }
  }
  function play() {
    if (!clips.length) return;
    if (position >= end) position = 0;
    generation++;
    playing = true;
    send("timeline_play", {clips: clips.map(payload), looped, from: position});
  }
  export function stop(reset = true) {
    generation++;
    if (playing) send("timeline_stop");
    playing = false;
    if (reset) { position = 0; lane.scrollLeft = 0; }
  }
  function toggle() { if (playing) stop(false); else play(); }
  function rewind() {
    position = 0;
    lane.scrollLeft = 0;
    if (playing) play();
  }
  function loop() {
    looped = !looped;
    save();
    if (playing) send("timeline_set_loop", {looped});
  }
  const scrubbing = () => gesture?.kind === "scrub";
  async function status() {
    if (!playing || polling || scrubbing()) return;
    polling = true;
    const run = generation;
    try {
      await commands;
      if (run !== generation || !playing) return;
      const st = await invoke<Status>("timeline_status");
      if (run !== generation || disposed || gesture?.kind === "scrub") return;
      playing = st.playing;
      position = st.position;
      if (gesture) return;
      const px = position * pps;
      if (px < lane.scrollLeft || px > lane.scrollLeft + visible - 16)
        lane.scrollLeft = Math.max(0, px - visible * .12);
    } catch (e) {
      if (run === generation) { stop(false); flash(String(e)); }
    } finally { polling = false; }
  }

  function zoom(value: number, anchor = visible / 2) {
    const at = (lane.scrollLeft + anchor) / pps;
    pps = clampPps(value);
    save();
    requestAnimationFrame(() => {
      if (!disposed) lane.scrollLeft = Math.max(0, at * pps - anchor);
    });
  }
  function fit() {
    lane.scrollLeft = 0;
    zoom((visible - 12) / Math.max(MIN_LEN, end), 0);
  }
  function wheel(e: WheelEvent) {
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    zoom(pps * Math.exp(-e.deltaY * .0025), Math.max(0, e.clientX - lane.getBoundingClientRect().left - lane.clientLeft - HEADER));
  }

  type Gesture =
    | {kind: "scrub"}
    | {kind: "trim"; side:"left"|"right"; before:Snapshot; clip:Clip; x:number}
    | {kind: "source"; sound: Sound; x: number; y: number}
    | {kind: "move"; before: Snapshot; clip: Clip; dx: number; x: number; y: number; copy: boolean};
  let gesture: Gesture | null = null;
  let ghost: {start: number; track: number; dur: number; name: string} | null = null;
  let moved = false;
  function point(e: PointerEvent) {
    const r = lane.getBoundingClientRect();
    const x = e.clientX - r.left - lane.clientLeft - HEADER;
    const y = e.clientY - r.top - lane.clientTop - RULER;
    const track = Math.floor((y + lane.scrollTop) / ROW);
    return {time: Math.max(0, (x + lane.scrollLeft) / pps), track,
      inside: x >= 0 && y >= 0 && e.clientX < r.right && e.clientY < r.bottom && track < TRACKS};
  }
  function start(e: PointerEvent, action: Gesture) {
    if (e.button !== 0) return;
    moved = false;
    gesture = action;
    // The clip element is replaced when crossing tracks; capture on the stable lane.
    const target = action.kind === "move" || action.kind === "trim" ? lane : e.currentTarget as HTMLElement;
    target.setPointerCapture(e.pointerId);
    if (action.kind === "scrub") {
      selected = "";
      position = point(e).time;
    }
  }
  function grab(e: PointerEvent, clip: Clip) {
    selected = clip.id;
    start(e, {kind:"move", clip, before:snapshot(), x:e.clientX, y:e.clientY,
      dx:point(e).time - clip.start, copy:e.altKey});
  }
  function move(e: PointerEvent) {
    const g = gesture;
    if (!g) return;
    const p = point(e);
    if (g.kind === "scrub") { position = Math.min(span / pps, p.time); return; }
    if (g.kind === "trim") {
      const c = g.clip;
      const min = Math.min(.025, c.source);
      const delta = (e.clientX - g.x) / pps;
      if (!moved && Math.abs(delta * pps) < 2) return;
      moved = true;
      const shift = g.side === "left"
        ? Math.max(-c.offset, Math.min(c.dur-min, snap(c.start+delta)-c.start)) : 0;
      const dur = g.side === "left" ? c.dur-shift
        : Math.max(min, Math.min(c.source-c.offset, snap(c.start+c.dur+delta)-c.start));
      clips = g.before.clips.map(item => item !== c ? item : {...c,
        offset:c.offset+shift, start:c.start+shift, dur,
        fadeIn:Math.min(c.fadeIn,dur), fadeOut:Math.min(c.fadeOut,dur)});
      return;
    }
    if (!moved && Math.hypot(e.clientX-g.x, e.clientY-g.y) < 4) return;
    moved = true;
    if (g.kind === "source") {
      ghost = p.inside ? {track:p.track, start:snap(p.time), dur:duration(g.sound), name:label(g.sound)} : null;
      return;
    }
    const clip = {...g.clip, start:snap(p.time-g.dx), track:Math.max(0, Math.min(TRACKS-1, p.track))};
    if (g.copy) {
      selected = String(nextId);
      clips = [...g.before.clips, {...clip, id:selected}];
    } else clips = g.before.clips.map(c => c.id === clip.id ? clip : c);
  }
  function finish(cancel = false) {
    const g = gesture;
    gesture = null;
    if (!g) return;
    if (g.kind === "scrub") {
      if (playing) play();
    } else if (g.kind === "source") {
      if (!cancel && ghost) add(g.sound, ghost.start, ghost.track);
      ghost = null;
    } else if (moved) {
      if (cancel) {
        clips = g.before.clips;
        selected = g.before.selected;
      } else {
        if (g.kind === "move" && g.copy) nextId++;
        remember(g.before);
        sync(g.before.clips);
      }
    }
  }
  function menu(e: MouseEvent, id: string) {
    e.preventDefault();
    selected = id;
    context = {id, x:Math.min(e.clientX, innerWidth-190), y:Math.min(e.clientY, innerHeight-92)};
  }
  function key(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.target as HTMLElement)?.matches('input[type="number"]')) {
      (e.target as HTMLInputElement).blur();
      return;
    }
    if (e.key === "Escape") { context = null; finish(true); selected = ""; return; }
    if (gesture || e.defaultPrevented || (e.target as HTMLElement)?.matches("input:not([type=range]), textarea, [contenteditable=true]")) return;
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === "z") restore(e.shiftKey);
    else if (mod && e.key.toLowerCase() === "d") { if (selected) duplicate(selected); }
    else if (e.code === "Space") { if (!e.repeat) toggle(); }
    else if (selected && ["Delete","Backspace"].includes(e.key)) remove(selected);
    else return;
    context = null;
    e.preventDefault();
  }
  onMount(() => {
    load();
    lane.addEventListener("wheel", wheel, {passive:false});
    poll = setInterval(status, 50);
    return () => {
      disposed = true;
      clearInterval(poll);
      clearTimeout(timer);
      lane.removeEventListener("wheel", wheel);
      if (playing) stop(false);
    };
  });
</script>

<svelte:window onkeydown={key} onpointermove={move} onpointerup={() => finish()}
  onpointercancel={() => finish(true)} onblur={() => finish(true)}
  onpointerdown={e => { if (!(e.target as HTMLElement).closest(".clip-menu")) context = null; }} />

<div class="timeline" style="--header:{HEADER}px;--row:{ROW}px;--ruler:{RULER}px">
  <aside>
    <h3>Sounds</h3>
    <label><Search size={14}/><input placeholder="Search sounds" bind:value={search}/>
      {#if search}<button title="Clear search" onclick={() => search = ""}><X size={14}/></button>{/if}
    </label>
    <div class="sources">
      {#each filtered as s (s.path)}
        <button class="source" title="{label(s)} · Drag to track or click to add"
          onpointerdown={e => start(e, {kind:"source",sound:s,x:e.clientX,y:e.clientY})}
          onclick={e => { if (!moved || !e.detail) add(s); }}>
          <Music size={14}/><span>{label(s)}</span><small>{fmt(duration(s))}</small><Plus size={14}/>
        </button>
      {:else}<p>{search ? "No matching sounds" : "Add sounds to your library first."}</p>{/each}
    </div>
  </aside>
  <PaneDivider pane="Timeline" min={150} offset={24} />
  <section>
    <div class="transport">
      <button title="Return to start" onclick={rewind}><SkipBack size={15}/></button>
      <button class="play" title={playing ? "Pause (Space)" : "Play (Space)"} disabled={!clips.length} onclick={toggle}>
        {#if playing}<Pause size={17} fill="currentColor"/>{:else}<Play size={17} fill="currentColor"/>{/if}
      </button>
      <button title="Stop" onclick={() => stop()}><Square size={14} fill="currentColor"/></button>
      <button title="Loop" aria-pressed={looped} onclick={loop}><Repeat size={16}/></button>
      <output>{fmt(position,true)}<small> / {fmt(end)}</small></output>
      <button title="Undo (Ctrl+Z)" disabled={!past.length} onclick={() => restore()}><Undo size={16}/></button>
      <button title="Redo (Ctrl+Shift+Z)" disabled={!future.length} onclick={() => restore(true)}><Redo size={16}/></button>
      <button title="Snap to 100 ms" aria-pressed={magnetic} onclick={() => {magnetic = !magnetic; save();}}><Magnet size={16}/></button>
      <div class="zoom">
        <button title="Zoom out" onclick={() => zoom(pps / 1.5)}><Minus size={14}/></button>
        <input type="range" min="0" max="1000" aria-label="Zoom" value={sliderFromPps(pps)}
          oninput={e => zoom(ppsFromSlider(e.currentTarget.valueAsNumber))}/>
        <button title="Zoom in" onclick={() => zoom(pps * 1.5)}><Plus size={14}/></button>
        <button title="Fit arrangement" onclick={fit}>Fit</button>
      </div>
      <button class="export" title="Export stereo WAV · 48 kHz" disabled={!clips.length || exporting} onclick={exportWav}>
        <Download size={14}/>{exporting ? "Exporting…" : "WAV"}
      </button>
      <button title="Clear arrangement" disabled={!clips.length} onclick={() => remove()}><Trash2 size={15}/></button>
    </div>

    <div class="lane" bind:this={lane} bind:clientWidth={width} onscroll={() => scroll = lane.scrollLeft}>
      <div class="sheet" style="width:{span+HEADER}px;--step:{major*pps}px">
        <div class="ruler">
          <button title="Seek" class="seek" onpointerdown={e => start(e,{kind:"scrub"})}>
            {#each ticks as t}
              {#if t * pps < span - 45}<span style="left:{t*pps}px">{major < 1 ? t.toFixed(1)+"s" : fmt(t)}</span>{/if}
            {/each}
            <i style="left:{position*pps}px"></i>
          </button>
          <div class="corner">Tracks</div>
        </div>
        {#each names as name,i}
          <div class="track" style="--color:{colors[i]}">
            <button class="grid" aria-label="Seek on {name}" onpointerdown={e => start(e,{kind:"scrub"})}></button>
            {#each clips.filter(c => c.track === i) as clip (clip.id)}
              <button class="clip" class:silent={mix[i].mute || (solo && !mix[i].solo) || !mix[i].volume || !clip.gain} class:selected={selected === clip.id}
                style="left:{HEADER+clip.start*pps}px;width:{Math.max(5,clip.dur*pps)}px"
                title="{clip.name} · {fmt(clip.dur,true)}" onpointerdown={e => grab(e,clip)}
                oncontextmenu={e => menu(e,clip.id)} onclick={e => { if (!e.detail) selected = clip.id; }}>
                <div class="caption"><span>{clip.name}</span>{#if clip.dur*pps > 92}<small>{clip.dur.toFixed(2)}s</small>{/if}</div>
                <div class="wave"><Waveform path={clip.path} width={clip.dur*pps} from={clip.offset/clip.source} to={(clip.offset+clip.dur)/clip.source}/></div>
                {#if clip.fadeIn}<i class="fade in" style="width:{clip.fadeIn/clip.dur*100}%"></i>{/if}
                {#if clip.fadeOut}<i class="fade out" style="width:{clip.fadeOut/clip.dur*100}%"></i>{/if}
              </button>
              {#if selected === clip.id}
                {#each ["left","right"] as side}
                  <button class="handle" title={side === "left" ? "Trim start" : "Trim end"}
                    style="left:{HEADER+(clip.start+(side === 'left' ? 0 : clip.dur))*pps-4}px"
                    onpointerdown={e => start(e,{kind:"trim",side:side === "left" ? "left" : "right",clip,before:snapshot(),x:e.clientX})}></button>
                {/each}
              {/if}
            {/each}
            {#if ghost && ghost.track === i}
              <div class="clip ghost" style="left:{HEADER+ghost.start*pps}px;width:{ghost.dur*pps}px">{ghost.name}</div>
            {/if}
            <div class="name">
              <b>0{i+1}</b>
              <input aria-label="Track {i+1} name" maxlength="28" value={name}
                onchange={e => {rename(i,e.currentTarget.value); e.currentTarget.value = names[i];}}
                onkeydown={e => { if (e.key === "Enter") e.currentTarget.blur(); }}/>
              <div class="mixer">
                <button title="Mute {name}" aria-pressed={mix[i].mute} onclick={() => adjust(i,{mute:!mix[i].mute})}>M</button>
                <button title="Solo {name}" aria-pressed={mix[i].solo} onclick={() => adjust(i,{solo:!mix[i].solo})}>S</button>
                <input type="range" aria-label="{name} volume" title="{Math.round(mix[i].volume*100)}%" min="0" max="2" step=".01"
                  value={mix[i].volume} onchange={e => adjust(i,{volume:e.currentTarget.valueAsNumber})}/>
              </div>
            </div>
          </div>
        {/each}
        <div class="line" style="left:{HEADER+position*pps}px"></div>
        {#if !clips.length && !ghost}
          <div class="empty" style="width:{visible}px;left:{HEADER+scroll}px">Drag sounds here or click a sound to add it</div>
        {/if}
      </div>
    </div>
    {#if active}
      {@const c = active}
      <div class="inspector">
        <strong title={c.name}>{c.name}</strong>
        <label>Volume <input type="range" min="0" max="2" step=".01" value={c.gain}
          onchange={e => changeClip(c,{gain:e.currentTarget.valueAsNumber})}/>{Math.round(c.gain*100)}%</label>
        <label>Fade in <input type="number" min="0" max={c.dur} step=".05" value={c.fadeIn} onchange={e => fade(c,"fadeIn",e.currentTarget)}/>s</label>
        <label>Fade out <input type="number" min="0" max={c.dur} step=".05" value={c.fadeOut} onchange={e => fade(c,"fadeOut",e.currentTarget)}/>s</label>
        <button title="Restore full source length" disabled={c.dur >= c.source}
          onclick={() => changeClip(c,{start:Math.max(0,c.start-c.offset),offset:0,dur:c.source})}>Reset trim</button>
        <button title="Deselect clip" onclick={() => selected=""}><X size={14}/></button>
      </div>
    {:else}
    <footer>{clips.length} {clips.length === 1 ? "clip" : "clips"} · {magnetic ? "Snap 100 ms" : "Free placement"}
      <span>Space to play · Alt-drag to copy · Ctrl-scroll to zoom</span>
    </footer>
    {/if}
  </section>
  {#if context}
    {@const id = context.id}
    <div class="clip-menu" style="left:{context.x}px;top:{context.y}px">
      <button onclick={() => {duplicate(id); context=null;}}><Copy size={14}/> Duplicate <small>Ctrl+D</small></button>
      <button onclick={() => {remove(id); context=null;}}><Trash2 size={14}/> Delete <small>Del</small></button>
    </div>
  {/if}
  {#if toast}<div class="toast" role="status">{toast}</div>{/if}
</div>

<style>
  .timeline {
    position:relative;
    --pane-size: clamp(150px, var(--pane-width, clamp(150px,19vw,250px)), 48vw);
    padding:12px 16px; display:flex; flex:1; min-height:0; min-width:0; gap:16px; font-size:12px; color:#eeeef4; user-select:none; }
  button,input { font:inherit; color:inherit; background:none; border:0; min-width:0; padding:0; margin:0; box-shadow:none; }
  button { display:flex; align-items:center; justify-content:center; border-radius:8px; cursor:pointer; height:30px; min-width:30px; }
  button:hover:not(:disabled) { background-color:#ffffff10; }
  button:disabled { opacity:.34; cursor:default; }
  button[aria-pressed=true] { color:#c4afff; background:#ae89ff21; }
  aside,section { display:flex; flex-direction:column; min-width:0; min-height:0; }
  aside { flex:none; width:var(--pane-size); gap:10px; }
  h3 { font-size:15px; margin:2px 0; }
  label,.source,.name,.caption,footer,.clip-menu button { display:flex; align-items:center; gap:8px; }
  label { color:#97979f; background:#ffffff09; border:1px solid #ffffff12; border-radius:10px; padding:0 9px; min-height:32px; }
  label input,.name input { flex:1; height:26px; }
  .sources { overflow:auto; }
  .source { width:100%; height:37px; padding:0 7px; cursor:grab; touch-action:none; }
  .source :global(svg) { color:#9696ab; }
  .source :global(svg:last-child),.source:hover small { display:none; }
  .source:hover :global(svg:last-child) { display:block; }
  .source span,.caption span { flex:1; text-align:left; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  small,footer,p { font-size:11px; font-weight:400; color:#92929d; font-variant-numeric:tabular-nums; }
  section { flex:1; gap:10px; }
  .transport,.clip-menu,.toast { border:1px solid #ffffff17; background:linear-gradient(#ffffff0a,#ffffff02),#101013eb; box-shadow:inset 0 1px #ffffff06,0 6px 24px #0005; backdrop-filter:blur(22px); border-radius:15px; }
  .transport,.zoom { display:flex; align-items:center; gap:3px; }
  .transport { padding:8px; flex-wrap:wrap; }
  .play,.play:hover:not(:disabled) { border-radius:50%; width:34px; height:34px; background:#eeeef5; color:black; }
  output { margin:0 auto 0 8px; font:500 15px monospace; letter-spacing:-.4px; white-space:nowrap; }
  .zoom { border-left:1px solid #ffffff14; margin-left:4px; padding-left:4px; }
  .zoom input { width:clamp(46px,6vw,110px); accent-color:#bfa7ff; }
  .lane { flex:1; overflow:auto; border:1px solid #ffffff15; border-radius:13px; background:#030304; }
  .sheet { position:relative; min-height:100%; overflow:clip; }
  .track { height:var(--row); position:relative; border-bottom:1px solid #ffffff0f; box-sizing:border-box; }
  .name,.corner { position:sticky; left:0; z-index:4; box-sizing:border-box; height:100%; width:var(--header); padding:0 9px; background:#0e0e11; border-right:1px solid #ffffff12; }
  b { color:var(--color); font-size:10px; font-weight:600; }
  .name input:hover { background:#ffffff09; }
  .ruler { height:var(--ruler); position:sticky; top:0; z-index:6; background:#101013; }
  .corner { display:flex; align-items:center; font-size:11px; color:#aaaab3; }
  .grid,.seek { position:absolute; inset:0 0 0 var(--header); height:100%; border-radius:0; touch-action:none; cursor:crosshair; }
  .grid { background-image:linear-gradient(90deg,#ffffff10 1px,transparent 1px),linear-gradient(90deg,#ffffff07 1px,transparent 1px); background-size:var(--step) 100%,calc(var(--step) / 4) 100%; }
  .grid:hover:not(:disabled) { background-color:#ffffff03; }
  .seek { background:linear-gradient(90deg,#ffffff30 1px,transparent 1px) left bottom / calc(var(--step) / 4) 5px repeat-x; }
  .seek span { position:absolute; top:6px; font:10px monospace; color:#aeaeb8; padding-left:4px; }
  .line,.seek i { position:absolute; background:#fafafa; pointer-events:none; z-index:3; }
  .line { width:1px; top:0; bottom:0; }
  .seek i { bottom:0; width:12px; height:14px; translate:-50%; clip-path:polygon(0 0,100% 0,100% 60%,50% 100%,0 60%); }
  .clip { position:absolute; top:4px; bottom:4px; height:auto; min-width:0; display:block; border-radius:7px; border:1px solid color-mix(in srgb,var(--color) 48%,transparent); color:var(--color); background:color-mix(in srgb,var(--color) 22%,#050507); cursor:grab; touch-action:none; overflow:hidden; }
  .clip:hover:not(:disabled) { background-color:color-mix(in srgb,var(--color) 28%,#050507); }
  .clip.selected { border-color:white; box-shadow:0 0 0 1px var(--color); z-index:2; }
  .clip:active { cursor:grabbing; }
  .caption { background:#ffffff09; padding:0 7px; height:22px; color:color-mix(in srgb,var(--color) 50%,white); font-weight:550; font-size:11px; }
  .caption small { color:inherit; opacity:.8; }
  .wave { height:calc(100% - 22px); padding:3px; box-sizing:border-box; }
  .ghost { opacity:.7; pointer-events:none; border-style:dashed; }
  .empty { position:absolute; top:180px; text-align:center; color:#aaaab3; pointer-events:none; }
  .name { flex-wrap:wrap; row-gap:0; align-content:center; }
  .mixer,.inspector { display:flex; align-items:center; gap:5px; }
  .mixer { width:100%; }
  .mixer button { min-width:22px; height:21px; border-radius:5px; background:#ffffff0a; font-size:10px; font-weight:600; }
  .mixer button[aria-pressed=true] { color:black; background:var(--color); }
  .mixer input { width:55px; accent-color:var(--color); }
  .silent { opacity:.4; }
  .handle { position:absolute; top:22px; z-index:3; min-width:8px; height:25px; background:#fafafa; border:1px solid #0005; cursor:ew-resize; touch-action:none; }
  .handle:hover:not(:disabled) { background:#bfa7ff; }
  .fade { position:absolute; top:22px; bottom:0; background:#02020888; clip-path:polygon(0 0,100% 0,0 100%); pointer-events:none; }
  .in { left:0; }
  .out { right:0; transform:scaleX(-1); }
  .inspector { flex-wrap:wrap; font-size:11px; }
  .inspector strong { max-width:160px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; margin-right:auto; }
  .inspector label { gap:4px; min-height:28px; padding:0 6px; }
  .inspector input { color:white; width:52px; accent-color:#bfa7ff; }
  .export,.inspector button { padding:0 8px; gap:5px; }
  .export { color:#d5c8ff; background:#ad92ff14; }
  footer { justify-content:space-between; padding:0 3px; }
  .clip-menu,.toast { position:fixed; z-index:100; padding:6px; }
  .clip-menu button { width:164px; padding:0 8px; }
  .clip-menu small { margin-left:auto; }
  .toast { bottom:110px; pointer-events:none; left:50%; translate:-50%; padding:12px 18px; }
  @media(max-width:1000px) { footer span,output small { display:none; } .transport { gap:0; } }
</style>
