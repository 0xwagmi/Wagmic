<script lang="ts">
  import PaneDivider from "$lib/PaneDivider.svelte";
  import { Check, Eye, EyeOff } from "$lib/icons";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  import { CircleHelp } from "$lib/icons";
  import { THEMES } from "$lib/themes";

  export let theme: string;
  export let onTheme: (t: string) => void;
  export let onClearCache: () => void;
  export let mic: MicStatus | null = null;
  export let micBusy = false;
  export let onInstallMic: () => void = () => {};
  export let onRemoveMic: () => void = () => {};
  export let companion = false;
  export let onCompanion: (v: boolean) => void = () => {};
  export let discord = false;
  export let onDiscord: (v: boolean) => void = () => {};
  export let discordOk = true;
  export let lastfmKey = "";
  export let lastfmUser = "";
  export let onLastfm: (key: string, user: string) => Promise<boolean>;
  export let denoise = false;
  export let onDenoise: (v: boolean) => void = () => {};

  type MicStatus = {
    present: boolean;
    source: string;
    sink: string;
    persistent: boolean;
    can_manage: boolean;
  };

  // credentials start hidden; the eye reveals them for a moment of checking
  let showKey = false;
  let showUser = false;
  let secretState = "";
  /** the "?" toggles: explanation on demand instead of a wall of text */
  let helpOnline = false;
  let helpDiscord = false;
  let helpMic = false;

  // what is on disk, so "clear" is an informed choice rather than a leap
  let usage = { tracks_bytes: 0, tracks_files: 0, logs_bytes: 0 };
  let cleared = "";

  const mb = (b: number) =>
    b >= 1024 ** 3 ? `${(b / 1024 ** 3).toFixed(1)} GB` : b >= 1024 ** 2 ? `${Math.round(b / 1024 ** 2)} MB` : `${Math.round(b / 1024)} KB`;

  async function readUsage() {
    try {
      usage = await invoke("cache_usage");
    } catch {
      /* browser preview */
    }
  }

  async function wipe(kind: "art" | "tracks" | "logs") {
    try {
      const freed = await invoke<number>("cache_clear", { kind });
      cleared =
        kind === "art"
          ? "Cover art cleared"
          : kind === "tracks"
            ? `Freed ${mb(freed)}`
            : "Logs cleared";
      setTimeout(() => (cleared = ""), 2500);
      void readUsage();
      if (kind === "art") onClearCache();
    } catch (e) {
      cleared = String(e);
    }
  }

  import { Cog, Headphones, Mic, Repeat, Folder, Link2, Search, X, ListMusic } from "$lib/icons";
  import { getVersion } from "@tauri-apps/api/app";
  import { readPads } from "$lib/pads";

  export let page = "General";
  export let processing: boolean;
  export let secretBusy: boolean;
  export let secretError: string;
  export let onPads: () => void;
  export let onUpdate: () => Promise<void>;
  let query = "";
  let pane: HTMLDivElement;
  let search: HTMLInputElement;
  let version = "";
  let checking = false;
  let updateError = "";
  let draftKey = "";
  let draftUser = "";
  let dirty = false;
  let assigned: ReturnType<typeof readPads> = [];

  const pages = [
    { name: "General", icon: Cog, terms: "startup open launch compact list grid library density layout" },
    { name: "Audio", icon: Headphones, terms: "output route call monitor headphones test reconnect devices sink" },
    { name: "Microphone", icon: Mic, terms: "input voice gain hear myself virtual mic noise reduction rnnoise suppression" },
    { name: "Playback", icon: Repeat, terms: "master volume sound loop retrigger layer choke toggle" },
    { name: "Shortcuts", icon: ListMusic, terms: "pads keys keyboard hotkeys bindings" },
    { name: "Appearance", icon: Eye, terms: "theme color companion" },
    { name: "Integrations", icon: Link2, terms: "discord presence online last.fm lastfm username api key" },
    { name: "Storage", icon: Folder, terms: "maintenance cache clear logs music art" },
    { name: "About", icon: CircleHelp, terms: "version update license platform" }
  ];
  $: matches = pages.filter(p => (p.name + " " + p.terms).toLowerCase().includes(query.trim().toLowerCase()));
  $: current = matches.find(p => p.name === page) ?? matches[0];
  $: if (pane && current) pane.scrollTop = 0;
  $: if (current?.name !== "Integrations") showKey = showUser = false;
  $: if (!dirty) {
    draftKey = lastfmKey;
    draftUser = lastfmUser;
  }

  function select(name: string) {
    page = name;
    query = "";
    showKey = showUser = false;
  }
  function find(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      e.preventDefault();
      search.select();
    }
  }

  async function saveSecret() {
    secretState = "";
    if (await onLastfm(draftKey.trim(), draftUser.trim())) {
      dirty = false;
      showKey = showUser = false;
      secretState = "Saved";
    }
  }

  async function checkUpdate() {
    checking = true;
    updateError = "";
    try { await onUpdate(); }
    catch { updateError = "Could not check for updates. Try again later."; }
    finally { checking = false; }
  }

  onMount(() => {
    assigned = readPads().filter(p => p.hotkey);
    void readUsage();
    void getVersion().then(v => version = v).catch(() => {});
  });
</script>

<svelte:window onkeydown={find} />
<div class="settings">
  <nav aria-label="Settings sections">
    <h1>Settings</h1>
    <div class="filter">
      <Search size={14} />
      <input type="search" placeholder="Find a setting" aria-label="Find a setting" bind:this={search} bind:value={query}
        onkeydown={e => { if (e.key === "Escape") query = ""; else if (e.key === "Enter" && current) select(current.name); }} />
      {#if query}<button aria-label="Clear search" onclick={() => query = ""}><X size={13} /></button>{/if}
    </div>
    {#each matches as p}
      <button class="category" aria-current={current === p ? "page" : undefined} onclick={() => select(p.name)}>
        <svelte:component this={p.icon} size={16} />{p.name}
      </button>
    {/each}
  </nav>
  <PaneDivider pane="Settings" min={158} max={340} />
  <div class="pane" bind:this={pane}>
   <div class="inner">
    {#if current}
    <h1>{current.name}</h1>
    {#if current.name === "General"}
      <section><h2>Startup</h2><slot name="startup" /></section>
      <section><h2>Library layout</h2><slot name="general" />
        <p class="muted">Switch between artwork tiles and a denser track list.</p>
      </section>
    {:else if current.name === "Audio"}
      <section><h2>Routing</h2><slot name="audio" />
        <p class="muted">Call output sends audio to your virtual device. Monitor playback lets you listen locally.</p>
      </section>
    {:else if current.name === "Microphone"}
      <section><h2>Voice</h2><slot name="input" /></section>
      <section><fieldset disabled={processing}>
    <h2>
      Virtual microphone
      <button
        class="help"
        class:on={helpMic}
        aria-expanded={helpMic}
        title="What keeping it across restarts means"
        onclick={() => (helpMic = !helpMic)}
      >
        <CircleHelp size={13} />
      </button>
    </h2>
    <div class="row" style="margin-top:10px">
      <button
        class="toggle"
        class:on={denoise}
        role="switch"
        aria-checked={denoise}
        onclick={() => onDenoise(!denoise)}
      >
        <span class="track"><span class="knob"></span></span>
        <span>Noise reduction (RNNoise)</span>
      </button>
    </div>
    <p class="muted">
      Cleans your voice before it reaches the virtual mic, so Discord's own suppression can stay
      off. It would otherwise gate the sounds you play.
    </p>
    {#if !mic}
      <p class="muted">Checking…</p>
    {:else if !mic.can_manage}
      <p class="muted">
        Wagmify can't create a virtual microphone on this platform. Install
        <b>VB-CABLE</b> (Windows) or <b>BlackHole</b> (macOS), then choose
        <code>CABLE Input</code> / <code>BlackHole 2ch</code> as the output.
      </p>
    {:else}
      <p class="muted">
        {#if mic.present}Running{:else}Not running{/if} ·
        {#if mic.persistent}persists across restarts{:else}temporary (stops with Wagmify){/if}.<br />
        Discord should use <b>{mic.source}</b> as its input device.
      </p>
      <div class="row">
        {#if mic.persistent}
          <button class="btn" onclick={onRemoveMic} disabled={micBusy}>
            Remove persistent mic
          </button>
        {:else}
          <button class="btn" onclick={onInstallMic} disabled={micBusy}>
            Keep across restarts
          </button>
        {/if}
      </div>
        {#if helpMic}
          <p class="muted">
            Keeping it writes a PipeWire config, so the mic exists from login on and Discord always
            has a valid input, even with Wagmify closed. Removing it takes effect when PipeWire
            restarts.
          </p>
        {/if}
    {/if}
  </fieldset></section>

    {:else if current.name === "Playback"}
      <section><h2>Soundboard</h2><slot name="playback" />
        <p class="muted">Layer overlaps copies, Choke restarts the sound, and Toggle switches between play and stop.</p>
      </section>
    {:else if current.name === "Shortcuts"}
      <section><h2>Workspace</h2>
        <div class="binding">Search Library or Settings <kbd>Ctrl / ⌘ F</kbd></div>
        <div class="binding">Play or pause Timeline <kbd>Space</kbd></div>
        <div class="binding">Duplicate clip <kbd>Ctrl D</kbd></div>
        <div class="binding">Undo Timeline edit <kbd>Ctrl Z</kbd></div>
      </section>
      <section><h2>Pad hotkeys</h2>
        {#each assigned as pad}
          <div class="binding">{pad.name || "Pad " + pad.id}
            {#if pad.error || assigned.some(p => p !== pad && p.hotkey.toLowerCase() === pad.hotkey.toLowerCase())}Check binding{/if}
            <kbd>{pad.hotkey}</kbd>
          </div>
        {:else}<p class="muted">No hotkeys assigned yet.</p>{/each}
        <button class="btn" onclick={onPads}>Edit in Pads</button>
      </section>
    {:else if current.name === "Appearance"}
      <section>
    <h2>Theme</h2>
    <div class="themes">
      {#each THEMES as t (t.id)}
        <button class="theme" class:active={theme === t.id} onclick={() => onTheme(t.id)}>
          <span class="swatches">
            {#each t.swatch as c}<span class="dot" style="background:{c}"></span>{/each}
          </span>
          <span class="tname">{t.name}</span>
          {#if theme === t.id}<span class="tick"><Check size={13} /></span>{/if}
        </button>
      {/each}
    </div>
  </section>
<section>
    <h2>Companion</h2>
    <div class="row">
      <button
        class="toggle"
        class:on={companion}
        role="switch"
        aria-checked={companion}
        onclick={() => onCompanion(!companion)}
      >
        <span class="track"><span class="knob"></span></span>
        <span>Show companion</span>
      </button>
    </div>
    <p class="muted">She idles in the corner and reacts to playback. Purely cosmetic.</p>
  </section>
    {:else if current.name === "Integrations"}
      <section>
    <h2>
      Discord
      <button
        class="help"
        class:on={helpDiscord}
        aria-expanded={helpDiscord}
        title="What this shows"
        onclick={() => (helpDiscord = !helpDiscord)}
        >
          <CircleHelp size={13} />
        </button>
    </h2>
    <div class="row">
      <button
        class="toggle"
        class:on={discord}
        role="switch"
        aria-checked={discord}
        onclick={() => onDiscord(!discord)}
      >
        <span class="track"><span class="knob"></span></span>
        <span>Show playback on my profile</span>
      </button>
    </div>
    {#if discord && !discordOk}
      <p class="muted">Discord is closed, so nothing is showing. It appears once Discord is open.</p>
    {:else if helpDiscord}
      <p class="muted">
        Your Discord profile shows the track you are playing. Wagmify talks to Discord on this
        machine only. No account is linked and nothing is sent anywhere else.
      </p>
    {/if}
  </section>
<section>
    <h2>
      Last.fm
      <button
        class="help"
        class:on={helpOnline}
        aria-expanded={helpOnline}
        title="What the Last.fm key is for"
        onclick={() => (helpOnline = !helpOnline)}
        >
          <CircleHelp size={13} />
        </button>
    </h2>
    {#if helpOnline}
      <p class="muted">
        Charts and search work without an account. A key adds your loved tracks and tag stations.
        Make one at
        <button class="inline" onclick={() => openUrl("https://www.last.fm/api/account/create")}
          >last.fm/api</button
        > and paste it here. Only the <em>API key</em> is needed, not the shared secret.
      </p>
      <p class="muted small">
        The key sits in its own scrambled file in Wagmify's folder, not in your settings. There is no
        system keyring yet, so treat it like any other secret on this machine.
      </p>
    {/if}
    <div class="fields">
        <label>
          <span>Last.fm API key</span>
          <div class="secret">
            <input
              type={showKey ? "text" : "password"}
              placeholder="paste your 32-character API key"
              autocomplete="off"
              spellcheck="false"
              bind:value={draftKey} disabled={secretBusy} oninput={() => { dirty = true; secretState = ""; }}
            />
            <button
              class="reveal"
              onclick={() => (showKey = !showKey)}
              title={showKey ? "Hide API key" : "Show API key"}
              aria-label={showKey ? "Hide API key" : "Show API key"}
            >
              {#if showKey}<EyeOff size={13} />{:else}<Eye size={13} />{/if}
            </button>
          </div>
        </label>
        <label>
          <span>Last.fm username</span>
          <div class="secret">
            <input
              type={showUser ? "text" : "password"}
              placeholder="your profile name, for loved tracks"
              autocomplete="off"
              spellcheck="false"
              bind:value={draftUser} disabled={secretBusy} oninput={() => { dirty = true; secretState = ""; }}
            />
            <button
              class="reveal"
              onclick={() => (showUser = !showUser)}
              title={showUser ? "Hide username" : "Show username"}
              aria-label={showUser ? "Hide username" : "Show username"}
            >
              {#if showUser}<EyeOff size={13} />{:else}<Eye size={13} />{/if}
            </button>
          </div>
        </label>
    </div>
    <div class="actions">
      <button class="btn" disabled={secretBusy || !dirty} onclick={saveSecret}>{secretBusy ? "Saving…" : "Save Last.fm"}</button>
      {#if dirty}<button class="act" disabled={secretBusy} onclick={() => dirty = false}>Discard</button>{/if}
      <span role="status" class:problem={!!secretError}>{secretError || secretState}</span>
    </div>
  </section>
    {:else if current.name === "Storage"}
      <section>
    <h2>Maintenance</h2>
    <div class="cache-list">
      <div class="cache-row">
        <span class="cache-name">Cover art</span>
        <span class="cache-size">in memory</span>
        <button class="act" onclick={() => void wipe("art")}>Clear</button>
      </div>
      <div class="cache-row">
        <span class="cache-name">Streamed music</span>
        <span class="cache-size">
          {usage.tracks_files ? `${usage.tracks_files} files · ${mb(usage.tracks_bytes)}` : "empty"}
        </span>
        <button class="act" onclick={() => void wipe("tracks")} disabled={!usage.tracks_files}>Clear</button>
      </div>
      <div class="cache-row">
        <span class="cache-name">Logs</span>
        <span class="cache-size">{usage.logs_bytes ? mb(usage.logs_bytes) : "empty"}</span>
        <button class="act" onclick={() => void wipe("logs")}>Clear</button>
      </div>
    </div>
    <p class="muted">Saved music lives in your library folder and is never removed here.</p>
    {#if cleared}<span class="ok">{cleared}</span>{/if}
  </section>
    {:else}
      <section>
    <h2>About</h2>
    <p class="muted">
      <b>Wagmify Soundboard</b>, {version || "desktop"}.<br />
      Audio: Linux (native PipeWire) · Windows/macOS (cpal).<br />
      MIT licensed.
    </p>
    <button class="btn" disabled={checking} onclick={checkUpdate}>{checking ? "Checking…" : "Check for updates"}</button>
    <span role="status">{updateError}</span>
  </section>
    {/if}
    {:else}
      <h1>No matching settings</h1><button class="btn" onclick={() => query = ""}>Clear search</button>
    {/if}
   </div>
  </div>
</div>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: 420px;
  }
  .fields label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    color: var(--text-3);
  }
  .fields input {
    background: var(--panel-2);
    border: 0;
    border-radius: 7px;
    color: var(--text);
    font-size: 12.5px;
    padding: 7px 10px;
    outline: none;
  }
  .fields input:focus { box-shadow: inset 0 0 0 1px var(--accent-dim); }
  .secret { position: relative; display: flex; align-items: center; }
  .secret input { flex: 1 1 auto; padding-right: 32px; }
  .secret input::placeholder { letter-spacing: 0; }
  .reveal {
    position: absolute;
    right: 4px;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text-3);
    cursor: pointer;
  }
  .reveal:hover { background: var(--panel-3); color: var(--text); }
  .inline {
    border: 0;
    background: none;
    color: var(--accent, #8b7bff);
    font: inherit;
    padding: 0;
    cursor: pointer;
    text-decoration: underline;
  }

  .settings {
    position:relative;
    --pane-default:clamp(184px,20vw,228px);
    --pane-size:clamp(158px, var(--pane-width, var(--pane-default)), 48vw);
    display:grid; grid-template-columns:var(--pane-size) minmax(0,1fr);
    flex:1; min-height:0; overflow:hidden; color:var(--text);
  }
  nav { overflow:auto; padding:23px 12px; border-right:1px solid var(--border); background:#ffffff03; }
  h1 { font-size:21px; letter-spacing:-.65px; font-weight:600; margin:0 0 18px; }
  nav h1 { margin-left:9px; }
  .filter,.category,.binding { display:flex; align-items:center; gap:10px; }
  .filter { border-radius:9px; background:var(--panel-2); border:1px solid var(--border); padding:0 9px; height:33px; margin-bottom:15px; color:var(--muted); }
  .filter:focus-within { border-color:var(--accent); }
  .filter input { min-width:0; width:0; flex:1; font:inherit; font-size:12px; background:none; border:0; outline:0; color:var(--text); }
  .filter input::-webkit-search-cancel-button { display:none; }
  .filter button,.category { background:none; color:var(--text-2); border:0; cursor:pointer; }
  .category { width:100%; padding:10px; margin:2px 0; font:inherit; font-size:13px; border-radius:9px; }
  .category:hover { background:#ffffff09; }
  .category[aria-current] { background:#ffffff10; color:var(--text); box-shadow:inset 0 0 0 1px #ffffff09; }
  .category[aria-current] :global(svg) { color:var(--accent-2); }
  .pane { min-width:0; overflow:auto; padding:24px clamp(18px,4vw,60px) 70px; }
  .inner { max-width:690px; margin:0 auto; }
  section {
    border-radius:15px; padding:15px 18px; margin-bottom:14px;
    background:linear-gradient(125deg,#ffffff07,#ffffff03),var(--panel);
    border:1px solid var(--border); box-shadow:inset 0 1px #ffffff04;
  }
  h2 { font-size:14px; letter-spacing:-.18px; font-weight:600; margin:0 0 9px; }
  .binding { min-height:40px; justify-content:space-between; font-size:13px; }
  .binding + .binding { border-top:1px solid var(--border); }
  kbd { font:12px monospace; padding:4px 7px; border-radius:5px; background:var(--panel-2); }
  .settings .toggle { width:100%; flex-direction:row-reverse; justify-content:space-between; min-height:32px; color:var(--text); }
  .settings .muted { margin:7px 0 2px; }
  .settings .fields { max-width:none; }
  .settings .fields input { min-width:0; height:32px; }
  .settings .fields label { color:var(--text-2); }
  .settings .track { background:#ffffff26; }
  .settings .toggle.on .track { background:var(--accent); }
  .settings .actions .btn:not(:disabled) { background:var(--accent); color:#100e16; font-weight:600; }
  .settings .btn:disabled { opacity:.5; }
  fieldset { min-width:0; padding:0; margin:0; border:0; }
  .problem { color:var(--warn,#f5b86b); }
  .actions { display:flex; gap:12px; align-items:center; margin-top:14px; font-size:12px; }
  @media (max-width:680px) {
    .settings { --pane-default:158px; }
    nav { padding:18px 6px; }
    .pane { padding:18px 10px; }
    section { padding:12px; }
  }
  .themes { display: flex; gap: 10px; flex-wrap: wrap; }
  .theme {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px 14px;
    cursor: pointer;
    color: var(--text);
    min-width: 120px;
  }
  .theme.active { border-color: var(--accent); box-shadow: 0 0 0 2px var(--accent-ring); }
  .swatches { display: flex; gap: 4px; }
  .dot { width: 18px; height: 18px; border-radius: 50%; border: 1px solid rgba(255, 255, 255, 0.12); }
  .tname { font-size: 13px; }
  .tick { position: absolute; top: 8px; right: 8px; color: var(--accent-2); }
  .row { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  /* borderless switch: only the knob and the track colour move */
  .toggle {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--muted);
    font-size: 13px;
    cursor: pointer;
  }
  .toggle.on { color: var(--text); }
  .track {
    position: relative;
    width: 32px;
    height: 18px;
    border-radius: 999px;
    background: var(--border);
    transition: background 140ms ease;
  }
  .toggle.on .track { background: var(--accent); }
  .knob {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    transition: transform 140ms ease;
  }
  .toggle.on .knob { transform: translateX(14px); }
  .toggle:focus-visible { outline: 2px solid var(--accent-2); outline-offset: 4px; border-radius: 6px; }
  .ok { color: var(--ok); font-size: 12px; }

  /* maintenance rows: name on the left, one quiet action on the right */
  .cache-list {
    display: flex;
    flex-direction: column;
    max-width: 520px;
    margin-top: 2px;
  }
  /* rows, not a boxed table: a hairline that fades out at both ends */
  .cache-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto 54px;
    align-items: baseline;
    gap: 16px;
    padding: 11px 2px;
    position: relative;
  }
  .cache-row + .cache-row::before {
    content: "";
    position: absolute;
    inset: 0 0 auto;
    height: 1px;
    background: linear-gradient(90deg, transparent, var(--border) 12%, var(--border) 88%, transparent);
  }
  .cache-name {
    font-size: 12.5px;
    color: var(--text);
    letter-spacing: -0.005em;
  }
  .cache-size {
    font-size: 11.5px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  /* the action is text until you aim at it */
  .act {
    justify-self: end;
    padding: 3px 0;
    border: 0;
    background: none;
    color: var(--text-3);
    font-size: 11.5px;
    cursor: pointer;
    transition: color 120ms ease;
  }
  .act:hover:not(:disabled) { color: var(--accent, #8b7bff); }
  .act:disabled { opacity: 0.4; cursor: default; }
  .act:focus-visible {
    outline: 2px solid var(--accent-2, #8b7bff);
    outline-offset: 3px;
    border-radius: 4px;
  }

  /* secondary action: quiet until hovered, still obviously a button */
  .btn {
    padding: 5px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: transparent;
    color: var(--text-2);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: border-color 120ms ease, color 120ms ease, background 120ms ease;
  }
  .btn:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--accent, #8b7bff);
    background: rgb(139 123 255 / 0.1);
  }
  .btn:disabled { opacity: 0.45; cursor: default; }
  .btn:focus-visible {
    outline: 2px solid var(--accent-2, #8b7bff);
    outline-offset: 2px;
  }

  .muted.small { font-size: 11px; line-height: 1.5; opacity: 0.9; }

  /* an explanation on request: a quiet "?" next to the heading */
  .help {
    width: 16px;
    height: 16px;
    margin-left: 6px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    line-height: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    vertical-align: middle;
    cursor: pointer;
    transition: color 120ms ease, background 120ms ease;
  }
  .help:hover { color: var(--text); background: var(--panel-3, rgb(255 255 255 / 0.06)); }
  .help.on {
    color: var(--accent, #8b7bff);
    background: rgb(139 123 255 / 0.16);
  }
  .muted { color: var(--muted); font-size: 12px; line-height: 1.5; }
</style>
