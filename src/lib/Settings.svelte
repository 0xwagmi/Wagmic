<script lang="ts">
  import { Check, Eye, EyeOff } from "$lib/icons";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { open } from "@tauri-apps/plugin-dialog";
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
  export let companion = true;
  export let onCompanion: (v: boolean) => void = () => {};
  export let discord = false;
  export let onDiscord: (v: boolean) => void = () => {};
  export let discordIcon = true;
  export let onDiscordIcon: (v: boolean) => void = () => {};
  export let discordOk = true;
  export let lastfmKey = "";
  export let lastfmUser = "";
  export let onLastfm: (key: string, user: string) => void = () => {};
  export let denoise = false;
  export let onDenoise: (v: boolean) => void = () => {};
  export let denoiseCfg: DenoiseCfg = { wet_db: 0, vad: false, vad_thres: 0.5, release_frames: 2 };
  export let onDenoiseCfg: (c: DenoiseCfg) => void = () => {};
  export let denoiseModel = "";
  export let onDenoiseModel: (p: string) => void = () => {};
  export let duckCfg: DuckCfg = {
    enabled: false,
    amount_db: -12,
    threshold_db: -35,
    attack_ms: 20,
    release_ms: 300,
  };
  export let onDuckCfg: (c: DuckCfg) => void = () => {};

  type DuckCfg = {
    enabled: boolean;
    amount_db: number;
    threshold_db: number;
    attack_ms: number;
    release_ms: number;
  };

  type DenoiseCfg = {
    wet_db: number;
    vad: boolean;
    vad_thres: number;
    release_frames: number;
  };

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
  let modelError = "";

  const base = (p: string) => p.split(/[\\/]/).pop() ?? p;

  // The slider speaks percent; the engine speaks dB of wet signal.
  $: amount = denoiseCfg.wet_db <= -60 ? 0 : Math.round(100 * 10 ** (denoiseCfg.wet_db / 20));
  $: releaseMs = denoiseCfg.release_frames * 10;

  function setAmount(v: number) {
    const wet_db = v <= 0 ? -60 : Math.min(0, 20 * Math.log10(v / 100));
    onDenoiseCfg({ ...denoiseCfg, wet_db });
  }
  function setGate(v: boolean) {
    onDenoiseCfg({ ...denoiseCfg, vad: v });
  }
  function setThreshold(v: number) {
    onDenoiseCfg({ ...denoiseCfg, vad_thres: v / 100 });
  }
  function setRelease(ms: number) {
    onDenoiseCfg({ ...denoiseCfg, release_frames: Math.round(ms / 10) });
  }

  async function chooseModel() {
    try {
      const picked = await open({
        multiple: false,
        filters: [{ name: "RNNoise model", extensions: ["rnn", "rnnn"] }],
      });
      if (typeof picked !== "string") return;
      await invoke("set_denoise_model", { path: picked });
      onDenoiseModel(picked);
      modelError = "";
    } catch (e) {
      modelError = String(e);
    }
  }

  async function clearModel() {
    try {
      await invoke("set_denoise_model", { path: null });
      onDenoiseModel("");
      modelError = "";
    } catch (e) {
      modelError = String(e);
    }
  }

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

  // the key is a credential: it lives in the backend's private store, not in prefs
  onMount(async () => {
    void readUsage();
    try {
      const key = (await invoke<string | null>("secret_get", { name: "lastfm.key" })) ?? "";
      const user = (await invoke<string | null>("secret_get", { name: "lastfm.user" })) ?? "";
      if (key || user) onLastfm(key, user || lastfmUser);
      secretState = key ? "stored" : "";
    } catch {
      /* no backend (browser preview) */
    }
  });

  async function saveSecret(key: string, user: string) {
    try {
      await invoke("secret_set", { name: "lastfm.key", value: key });
      await invoke("secret_set", { name: "lastfm.user", value: user });
      secretState = key ? "stored" : "";
    } catch {
      /* ignore */
    }
  }

</script>

<div class="settings">
  <section>
    <h2>
      Online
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
              value={lastfmKey}
              oninput={(e) => { const v = e.currentTarget.value; onLastfm(v, lastfmUser); void saveSecret(v, lastfmUser); }}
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
              value={lastfmUser}
              oninput={(e) => { const v = e.currentTarget.value; onLastfm(lastfmKey, v); void saveSecret(lastfmKey, v); }}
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
  </section>

  <section>
    <h2>Appearance</h2>
    <p class="muted">Theme</p>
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
        <span>{companion ? "Shown" : "Hidden"}</span>
      </button>
    </div>
    <p class="muted">She idles in the corner and reacts to playback. Purely cosmetic.</p>
  </section>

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
        <span>{discord ? "Shown in your profile" : "Off"}</span>
      </button>
    </div>
    {#if discord}
      <div class="row sub">
        <button
          class="toggle"
          class:on={discordIcon}
          role="switch"
          aria-checked={discordIcon}
          onclick={() => onDiscordIcon(!discordIcon)}
        >
          <span class="track"><span class="knob"></span></span>
          <span>{discordIcon ? "App icon beside your name" : "No icon"}</span>
        </button>
      </div>
    {/if}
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
    {#if denoise}
      <div class="tune">
        <label class="slider">
          <span>Strength</span>
          <input
            type="range"
            min="0"
            max="100"
            step="1"
            value={amount}
            oninput={(e) => setAmount(+e.currentTarget.value)}
          />
          <b>{amount}%</b>
        </label>
        <div class="row">
          <button
            class="toggle"
            class:on={denoiseCfg.vad}
            role="switch"
            aria-checked={denoiseCfg.vad}
            onclick={() => setGate(!denoiseCfg.vad)}
          >
            <span class="track"><span class="knob"></span></span>
            <span>Noise gate</span>
          </button>
        </div>
        {#if denoiseCfg.vad}
          <label class="slider">
            <span>Gate threshold</span>
            <input
              type="range"
              min="0"
              max="100"
              step="1"
              value={Math.round(denoiseCfg.vad_thres * 100)}
              oninput={(e) => setThreshold(+e.currentTarget.value)}
            />
            <b>{Math.round(denoiseCfg.vad_thres * 100)}%</b>
          </label>
          <label class="slider">
            <span>Gate release</span>
            <input
              type="range"
              min="0"
              max="500"
              step="10"
              value={releaseMs}
              oninput={(e) => setRelease(+e.currentTarget.value)}
            />
            <b>{releaseMs} ms</b>
          </label>
        {/if}
        <p class="muted small">
          100% removes the most noise. Lower it if your voice sounds thin. The gate mutes between
          words; leave it off if it cuts you off.
        </p>
        <div class="model-row">
          <span>Model</span>
          <span class="model-name" title={denoiseModel || "Built-in RNNoise model"}>
            {denoiseModel ? base(denoiseModel) : "Built-in"}
          </span>
          <button class="act" onclick={() => void chooseModel()}>Choose…</button>
          {#if denoiseModel}
            <button class="act" onclick={() => void clearModel()}>Reset</button>
          {/if}
        </div>
        {#if modelError}<p class="warn">{modelError}</p>{/if}
      </div>
    {/if}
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
  </section>

  <section>
    <h2>Ducking</h2>
    <div class="row">
      <button
        class="toggle"
        class:on={duckCfg.enabled}
        role="switch"
        aria-checked={duckCfg.enabled}
        onclick={() => onDuckCfg({ ...duckCfg, enabled: !duckCfg.enabled })}
      >
        <span class="track"><span class="knob"></span></span>
        <span>Lower sounds while I talk</span>
      </button>
    </div>
    {#if duckCfg.enabled}
      <div class="tune">
        <label class="slider">
          <span>Amount</span>
          <input
            type="range"
            min="3"
            max="30"
            step="1"
            value={Math.round(-duckCfg.amount_db)}
            oninput={(e) => onDuckCfg({ ...duckCfg, amount_db: -+e.currentTarget.value })}
          />
          <b>{Math.round(-duckCfg.amount_db)} dB</b>
        </label>
        <label class="slider">
          <span>Threshold</span>
          <input
            type="range"
            min="-60"
            max="-20"
            step="1"
            value={duckCfg.threshold_db}
            oninput={(e) => onDuckCfg({ ...duckCfg, threshold_db: +e.currentTarget.value })}
          />
          <b>{Math.round(duckCfg.threshold_db)} dB</b>
        </label>
        <label class="slider">
          <span>Release</span>
          <input
            type="range"
            min="50"
            max="1000"
            step="10"
            value={duckCfg.release_ms}
            oninput={(e) => onDuckCfg({ ...duckCfg, release_ms: +e.currentTarget.value })}
          />
          <b>{Math.round(duckCfg.release_ms)} ms</b>
        </label>
        <p class="muted small">
          Music and sounds step back while your mic hears speech, then return. Raise the threshold
          if room noise keeps triggering it.
        </p>
      </div>
    {/if}
  </section>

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

  <section>
    <h2>About</h2>
    <p class="muted">
      <b>Wagmify Soundboard</b>, early alpha.<br />
      Audio: Linux (native PipeWire) · Windows/macOS (cpal).<br />
      MIT licensed.
    </p>
  </section>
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
    flex: 1;
    overflow-y: auto;
    padding: 16px 20px;
  }
  /* Constrain the reading width, but let the scroll container stay full-bleed
     so its scrollbar sits at the window edge, not mid-screen. */
  section {
    max-width: 640px;
    margin-bottom: 22px;
  }
  h2 {
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted);
    margin: 0 0 8px;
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
  /* a setting that only exists while the one above it is on */
  .row.sub { margin-top: 10px; }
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

  /* denoiser knobs: label, track, value — one line each */
  .tune {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: 420px;
    margin: 12px 0 2px;
  }
  .slider {
    display: grid;
    grid-template-columns: 104px minmax(0, 1fr) 52px;
    align-items: center;
    gap: 10px;
    font-size: 11.5px;
    color: var(--text-3);
  }
  .slider b {
    font-weight: 500;
    color: var(--text-2);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .slider input[type="range"] {
    width: 100%;
    height: 4px;
    appearance: none;
    -webkit-appearance: none;
    background: var(--border);
    border-radius: 2px;
    outline: none;
  }
  .slider input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    -webkit-appearance: none;
    width: 13px;
    height: 13px;
    border-radius: 50%;
    background: var(--accent-2);
    cursor: pointer;
  }
  .slider input[type="range"]::-moz-range-thumb {
    width: 13px;
    height: 13px;
    border: 0;
    border-radius: 50%;
    background: var(--accent-2);
    cursor: pointer;
  }
  .slider input[type="range"]:focus-visible {
    outline: 2px solid var(--accent-2);
    outline-offset: 4px;
  }

  .model-row {
    display: grid;
    grid-template-columns: 104px minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 10px;
    font-size: 11.5px;
    color: var(--text-3);
  }
  .model-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-2);
  }
  .warn { color: var(--warn, #d8a13a); font-size: 11.5px; margin: 0; }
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
