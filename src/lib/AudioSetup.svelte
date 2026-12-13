<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { Check, ChevronDown, Headphones, Mic, X } from "$lib/icons";

  export let mic: { present: boolean; can_manage: boolean; source: string; sink: string } | null;
  export let routed: boolean;
  export let output: string;
  export let destination: string;
  export let busy: boolean;
  export let refresh: () => Promise<void>;
  export let connect: () => Promise<void>;
  export let create: () => Promise<void>;
  export let install: () => Promise<void>;

  let panel: HTMLDivElement;
  let os = "";
  let pending = false;
  let error = "";
  let feedback = "";
  onMount(() => {
    void invoke<{ os: string }>("platform").then(p => os = p.os).catch(() => {
      os = /Mac/.test(navigator.platform) ? "macos" : /Win/.test(navigator.platform) ? "windows" : "";
    });
  });

  async function run(action: () => Promise<void>, message = "") {
    pending = true;
    error = feedback = "";
    try {
      await action();
      feedback = message;
    } catch (e) {
      error = String(e);
    } finally {
      pending = false;
    }
  }

  $: ready = mic?.present && routed;
</script>

<button class="status" class:ready popovertarget="audio-setup" title="Audio setup" aria-label="Audio setup: {ready ? 'virtual mic selected' : mic?.present ? 'local output' : 'set up mic'}">
  {#if ready}<Check size={12} /> Mic selected
  {:else if mic?.present}<Headphones size={12} /> Local output
  {:else}Set up mic{/if}
  <ChevronDown size={12} />
</button>

<div id="audio-setup" popover="auto" bind:this={panel} role="region" aria-label="Audio setup">
  <header>
    <Mic size={17} />
    <h2>{ready ? "Virtual mic selected" : "Send sounds to Discord"}</h2>
    <button class="close" aria-label="Close audio setup" onclick={() => panel.hidePopover()}><X size={16} /></button>
  </header>
  {#if !mic?.present}
    <p>You can preview sounds locally. To share them in a call, set up a virtual microphone.</p>
    {#if mic?.can_manage}
      <div class="actions">
        <button class="primary" disabled={busy || pending} onclick={() => run(create)}>Create mic</button>
        <button disabled={busy || pending} onclick={() => run(install)}>Keep across restarts</button>
      </div>
    {:else if os === "macos"}
      <p>Install <b>BlackHole 2ch</b> with Homebrew, then check for devices again.</p>
      <code>brew install blackhole-2ch</code>
    {:else if os === "windows"}
      <p>Install <b>VB-CABLE</b> and restart Windows if prompted. Choose <b>CABLE Input</b> in Wagmify and <b>CABLE Output</b> in Discord.</p>
    {:else}
      <p>Connect a virtual audio device, then check for devices again.</p>
    {/if}
  {:else}
    <div class="route">
      <span>Wagmify output</span><b>{output}</b>
      <span>Discord input</span><b>{mic.source}</b>
    </div>
    {#if !routed}
      {#if destination}
        <button class="primary" disabled={pending} onclick={() => run(connect)}>Switch to {destination}</button>
      {:else}
        <p>Choose your virtual device under <b>Send to</b>. If it’s missing, check for devices again.</p>
      {/if}
    {/if}
  {/if}
  <details open={ready}>
    <summary>Discord settings</summary>
    <p>In <b>Voice &amp; Video → Input Device</b>, select {mic?.present ? mic.source : os === "windows" ? "CABLE Output" : os === "macos" ? "BlackHole 2ch" : "your virtual mic"}.</p>
    <p>If sounds cut out, try turning off noise suppression, echo cancellation and automatic gain control.</p>
  </details>
  <footer>
    <button class="retry" disabled={pending || busy} onclick={() => run(refresh, "Devices checked")}>
      {pending ? "Working…" : "Check devices"}
    </button>
    <span role="status">{feedback}</span>
  </footer>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  button {
    font: inherit; color: var(--text); cursor: pointer;
    display: inline-flex; gap: 5px; align-items: center;
    padding: 7px 10px; border-radius: 8px;
    background: var(--panel-3); border: 1px solid var(--line);
  }
  button:hover { filter: brightness(1.2); }
  button:disabled { opacity: .6; cursor: wait; }
  .status, .close, .retry { background: none; border: none; padding: 0; color: var(--accent-2); }
  .status { font-size: 11.5px; min-height: 20px; gap: 3px; }
  .ready { color: var(--muted); }
  .ready :global(svg:first-child) { color: var(--ok); }
  #audio-setup {
    position: fixed; inset: 58px auto auto 16px; margin: 0;
    width: min(350px, 100vw - 32px); max-height: calc(100vh - 76px);
    box-sizing: border-box; overflow: auto; overflow-wrap: anywhere;
    padding: 17px 18px; border-radius: 18px; color: var(--text-2);
    border: 1px solid rgb(193 170 255 / .2);
    box-shadow: inset 0 1px rgb(255 255 255 / .07), 0 16px 48px #0009;
    background: var(--panel); font-size: 13px; line-height: 1.5;
  }
  @supports (backdrop-filter: blur(1px)) {
    @media not (prefers-reduced-transparency: reduce) {
      #audio-setup {
        background: color-mix(in srgb, var(--panel) 90%, transparent);
        backdrop-filter: blur(24px) saturate(130%);
      }
    }
  }
  header, footer, .actions { display: flex; align-items: center; gap: 9px; }
  header, .retry { color: var(--accent-2); }
  b, h2 { color: var(--text); font-weight: 600; }
  h2 { margin: 0; font-size: 15px; letter-spacing: -.02em; }
  .close { margin-left: auto; padding: 4px; color: var(--muted); }
  .close:hover { background: var(--panel-3); }
  .primary { color: var(--bg); background: var(--accent-2); font-weight: 600; }
  .actions { flex-wrap: wrap; }
  code, .route { display: grid; border-radius: 9px; background: var(--bg); padding: 10px; margin: 12px 0; user-select: text; }
  .route { grid-template-columns: auto 1fr; gap: 6px 10px; }
  .route b { text-align: right; }
  details { margin: 14px 0; padding: 12px 0; border-block: 1px solid var(--line); }
  summary { cursor: pointer; color: var(--text); }
  p:last-child { margin-bottom: 0; }
  footer { font-size: 12px; justify-content: space-between; color: var(--muted); }
  .error { color: #ffacae; user-select: text; }
</style>
