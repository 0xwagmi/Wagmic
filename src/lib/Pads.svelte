<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { pads, save, empty, colors, chord, conflict, registerHotkeys, capturing, warning, saveWarning, type Pad } from "$lib/pads";
  import { Pencil, Check, X, Plus, Search, Play } from "$lib/icons";

  type Sound = { path:string; name:string; duration_secs:number|null };
  export let sounds: Sound[] = [];
  export let play: (path:string, label:string) => void;
  export let effects: {key:string; progress:number}[] = [];

  let editing = false;
  let selected = -1;
  let picker = false;
  let search: HTMLInputElement;
  let query = "";
  let limit = 60;
  let name = "";
  let problem = "";
  let hotkeysWork = true;
  let missing = new Set<string>();
  let scanError = false;
  let version = 0;
  let mounted = false;

  $: current = $pads[selected];
  $: byPath = new Map(sounds.map(s => [s.path,s]));
  $: matches = sounds.filter(s => s.name.toLowerCase().includes(query.trim().toLowerCase()));
  $: paths = [...new Set($pads.flatMap(p => p.soundPath ? [p.soundPath] : []))];
  $: if (mounted) void checkFiles(paths, sounds);

  async function checkFiles(files:string[], _library?:Sound[]) {
    const run = ++version;
    try {
      const bad = files.length ? await invoke<string[]>("unavailable_pad_files",{paths:files}) : [];
      if (run === version) { missing = new Set(bad); scanError = false; }
    } catch { if (run === version) scanError = true; }
  }

  onMount(() => {
    mounted = true;
    invoke<{global_hotkeys:boolean}>("platform").then(p => hotkeysWork = p.global_hotkeys).catch(() => {});
    const refresh = () => void checkFiles(paths);
    window.addEventListener("focus", refresh);
    window.addEventListener("keydown", keyboard, true);
    return () => {
      $capturing = false;
      window.removeEventListener("focus", refresh);
      window.removeEventListener("keydown", keyboard, true);
    };
  });

  function duration(seconds?:number|null) {
    if (!seconds) return "";
    const n = Math.ceil(seconds);
    return Math.floor(n/60)+":"+String(n%60).padStart(2,"0");
  }

  function patch(i:number, changes:Partial<Pad>) {
    save($pads.map(p => p.id === i ? {...p,...changes} : p));
  }

  function close() {
    selected = -1;
    $capturing = false;
    problem = "";
  }

  async function open(i:number, choose = !$pads[i].soundPath) {
    close();
    selected = i;
    name = $pads[i].name;
    picker = choose;
    query = "";
    limit = 60;
    await tick();
    if (choose) search?.focus();
  }

  function assign(i:number, sound:Sound) {
    patch(i,{soundPath:sound.path,name:sound.name});
    if (editing) void open(i,false);
    else close();
  }

  function trigger(p:Pad) {
    if (p.soundPath && !missing.has(p.soundPath)) play(p.soundPath,p.name);
  }

  function keyboard(e:KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      if (drag) drag = null;
      else if ($capturing) { $capturing = false; problem = ""; }
      else if (selected !== -1) close();
      else editing = false;
      return;
    }
    if (!$capturing) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat || /^(Control|Shift|Alt|Meta)/.test(e.code)) return;
    const hotkey = chord(e);
    problem = conflict(hotkey,selected,$pads);
    if (!problem) {
      $capturing = false;
      patch(selected,{hotkey});
    }
  }

  // Pointer events work even where native Tauri file drops consume HTML drag events.
  type Drag = { x:number; y:number; source:number|Sound; target:number; moving:boolean };
  let drag: Drag|null = null;
  let suppress = false;
  function start(e:PointerEvent,source:number|Sound) {
    suppress = false;
    if (e.button !== 0 || !e.isPrimary || $capturing) return;
    drag = {x:e.clientX,y:e.clientY,source,target:-1,moving:false};
  }
  function move(e:PointerEvent) {
    if (!drag || !e.isPrimary) return;
    if (!drag.moving && Math.hypot(e.clientX-drag.x,e.clientY-drag.y)<6) return;
    const el = document.elementFromPoint(e.clientX,e.clientY)?.closest<HTMLElement>("[data-pad]");
    suppress = true;
    drag = {...drag,moving:true,x:e.clientX,y:e.clientY,target:el ? Number(el.dataset.pad) : -1};
  }
  function drop(e:PointerEvent) {
    if (!drag || !e.isPrimary) return;
    const {moving,source,target} = drag;
    drag = null;
    if (!moving || target < 0 || target === source) return;
    if (typeof source !== "number") return assign(target,source);
    const list = [...$pads];
    [list[source], list[target]] = [list[target], list[source]];
    save(list);
    close();
  }
  function click(p:Pad) {
    if (suppress) return;
    if (editing || current || !p.soundPath || missing.has(p.soundPath || "")) {
      void open(p.id, !p.soundPath || missing.has(p.soundPath || ""));
    } else trigger(p);
  }
</script>

<svelte:window onpointermove={move} onpointerup={drop} onpointercancel={() => drag=null}
  onblur={() => { drag=null; $capturing=false; }} />
<div class="board">
  <header>
    <strong>Pads</strong>
    <span>{editing ? "Choose a pad to edit · Drag to swap" : "Click to play · Right-click to edit · Drag to swap"}</span>
    <button onclick={() => { close(); editing = !editing; }}>
      {#if editing}<Check size={14}/> Done{:else}<Pencil size={13}/> Edit pads{/if}
    </button>
  </header>
  {#if !hotkeysWork}<small>On Wayland, bind <code>wagmify --pad N</code> in desktop shortcuts instead.</small>{/if}
  {#if $saveWarning || $warning || scanError || $pads.some(p => p.error)}
    <div class="notice" role="status">
      {$saveWarning || $warning || (scanError ? "Unable to check sound files" : "Check highlighted shortcuts")}
      <button onclick={() => { registerHotkeys(true); void checkFiles(paths); }}>Retry</button>
    </div>
  {/if}
  <div class="body">
    <div class="grid">
      {#each $pads as p (p.id)}
        {@const bad = !!p.soundPath && missing.has(p.soundPath)}
        {@const voice = effects.findLast(v => v.key === p.soundPath)}
        <button class="tile" data-pad={p.id} class:filled={!!p.soundPath} class:active={!!voice}
          class:selected={selected === p.id || drag?.target === p.id} class:bad={bad || !!p.error}
          style:--tone={colors[p.color]} title={p.error || p.soundPath || "Add sound"}
          onpointerdown={e => start(e,p.id)}
          oncontextmenu={e => { e.preventDefault(); void open(p.id); }}
          onclick={() => click(p)}>
          <span class="top">{String(p.id+1).padStart(2,"0")}
            {#if p.hotkey}<kbd>{p.hotkey}</kbd>{/if}
          </span>
          {#if p.soundPath}
            <b>{p.name}</b>
            <span class="foot">
              {#if bad}File unavailable · Replace{:else if p.error}{p.error}
              {:else}{#if voice}<Play size={11} fill="currentColor"/> Playing{/if}
                {duration(byPath.get(p.soundPath)?.duration_secs)}{/if}
            </span>
            {#if voice}<i style:width={Math.min(100,Math.max(0,voice.progress*100))+"%"}></i>{/if}
          {:else}
            <span class="add"><Plus size={15}/> Add sound</span>
          {/if}
        </button>
      {/each}
    </div>
    {#if current}
      <aside aria-label="Pad options">
        <header><strong>Pad {selected+1}</strong>
          <button aria-label="Close pad options" onclick={close}><X size={15}/></button>
        </header>
        {#if picker}
          <label class="search"><Search size={14}/>
            <input bind:this={search} bind:value={query} oninput={() => limit=60}
              placeholder="Search sounds" aria-label="Search sounds"
              onkeydown={e => { if (e.key==="Enter" && matches.length) assign(selected,matches[0]); }}/>
          </label>
          <small>Choose a sound or drag it to any pad.</small>
          <div class="results">
            {#each matches.slice(0,limit) as sound}
              <button title={sound.path} onpointerdown={e => start(e,sound)}
                onclick={() => { if (!suppress) assign(selected,sound); }}>
                <span>{sound.name}</span><small>{duration(sound.duration_secs)}</small>
              </button>
            {:else}<small>{sounds.length ? "No matches" : "Add sounds to your Library first."}</small>{/each}
            {#if matches.length > limit}<button onclick={() => limit+=60}>Show more</button>{/if}
          </div>
          {#if current.soundPath}<button onclick={() => open(selected,false)}>Back to options</button>{/if}
        {:else}
          <button disabled={missing.has(current.soundPath || "")} onclick={() => trigger(current)}><Play size={13}/> Play</button>
          <button onclick={() => open(selected,true)}>Replace sound</button>
          <label>Pad name
            <input bind:value={name} maxlength="80" onchange={() => {
              name = name.trim() || current.name; patch(selected,{name});
            }} onkeydown={e => { if (e.key === "Enter") e.currentTarget.blur(); }}/>
          </label>
          <small>Accent</small>
          <div class="row">
            {#each Object.entries(colors) as [color,value]}
              <button class="dot" style:--tone={value} title={color} aria-label={color}
                aria-pressed={current.color===color} onclick={() => patch(selected,{color:color as Pad["color"]})}></button>
            {/each}
          </div>
          <small>Global shortcut</small>
          <div class="row">
            <button class="key" onclick={() => { problem=""; $capturing=!$capturing; }}>
              {$capturing ? "Press keys · Esc cancels" : current.hotkey || "Set hotkey"}
            </button>
            {#if current.hotkey}<button aria-label="Remove shortcut" onclick={() => {
              $capturing=false; problem=""; patch(selected,{hotkey:""});
            }}><X size={14}/></button>{/if}
          </div>
          {#if problem || current.error}<small class="notice" role="status">{problem || current.error}</small>{/if}
          <button class="clear" onclick={() => { patch(selected,empty(selected)); close(); }}>Clear pad</button>
        {/if}
      </aside>
    {/if}
  </div>
</div>
{#if drag?.moving}
  <div class="floating" style:left={drag.x+12+"px"} style:top={drag.y+12+"px"}>
    {typeof drag.source === "number" ? $pads[drag.source].name || "Empty pad" : drag.source.name}
  </div>
{/if}

<style>
  .board,.body,.grid,aside { min-height:0; min-width:0; flex:1; }
  .board,aside { display:flex; flex-direction:column; gap:12px; }
  .board { padding:16px 20px 20px; background:#000; }
  header,.body,.row,.search,button,.top,.foot,.add,.notice { display:flex; align-items:center; gap:8px; }
  header { gap:14px; font-size:12px; color:#9998a4; }
  header button { margin-left:auto; }
  strong { color:#f4f4f8; font-size:15px; }
  button,input,.floating { font:inherit; color:#e4e2ec; background:#ffffff08; border:1px solid #ffffff17; border-radius:8px; padding:8px 11px; min-width:0; }
  button { cursor:pointer; justify-content:center; user-select:none; }
  button:hover { background:#ffffff11; }
  button:disabled { opacity:.4; }
  button:focus-visible,input:focus-visible { outline:2px solid var(--accent); }
  .body { align-items:stretch; gap:16px; }
  .grid { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); grid-template-rows:repeat(4,minmax(90px,1fr)); gap:10px; overflow:auto; padding:2px; }
  .tile { position:relative; flex-direction:column; align-items:stretch; padding:12px 14px; overflow:hidden; border-radius:13px; color:#85838e; font-size:12px; background:#ffffff03; }
  .tile,.results button { touch-action:none; }
  .filled { background:linear-gradient(120deg,color-mix(in srgb,var(--tone) 8%,black),#ffffff04); border-color:color-mix(in srgb,var(--tone) 22%,black); }
  .tile:hover,.active,.selected { border-color:var(--tone); background:color-mix(in srgb,var(--tone) 12%,black); }
  .tile:active { transform:translateY(1px); }
  .top { position:absolute; inset:10px 12px auto; justify-content:space-between; font-size:11px; font-variant-numeric:tabular-nums; }
  .filled .top,.active .foot { color:var(--tone); }
  kbd,b,.results span,.floating { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  kbd { color:#d1cfd8; font:inherit; background:#ffffff0a; padding:2px 5px; border-radius:4px; }
  b { color:white; font-size:15px; text-align:left; font-weight:550; }
  .foot { position:absolute; bottom:10px; right:12px; left:14px; font-size:11px; }
  .add { justify-content:center; }
  i { position:absolute; bottom:0; left:0; height:3px; background:var(--tone); }
  aside { flex:0 0 240px; overflow:auto; padding:0 2px 2px 16px; border-left:1px solid #ffffff17; font-size:13px; }
  label,small { color:#aaa8b5; font-size:12px; }
  label { display:grid; gap:7px; }
  .search input,.key { flex:1; }
  .results { flex:1; min-height:80px; overflow:auto; }
  .results button { width:100%; justify-content:space-between; border:none; margin-bottom:3px; background-color:transparent; }
  .results button:hover { background:#ffffff0e; }
  .dot { border-radius:50%; width:24px; height:24px; padding:0; background:var(--tone); border:4px solid black; }
  .dot[aria-pressed=true],.dot:hover { outline:1px solid var(--tone); }
  .clear { margin-top:auto; }
  .notice,.bad .foot,.clear { color:#ffa5a5; font-size:12px; }
  .bad { border-color:#ff858565; }
  .floating { position:fixed; pointer-events:none; z-index:100; max-width:220px; background:#17121f; font-size:13px; }
  @media(max-width:960px) {
    .grid { grid-template-columns:repeat(auto-fit,minmax(136px,1fr)); grid-auto-rows:minmax(90px,1fr); }
    aside { flex-basis:200px; }
    header span { display:none; }
  }
</style>
