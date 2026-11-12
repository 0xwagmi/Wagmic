<script lang="ts">
  /**
   * "A new version is out." Shown once per release: dismissing remembers the
   * version, so nobody is nagged on every launch, but the next one still appears.
   */
  import { openUrl } from "@tauri-apps/plugin-opener";

  import CatMark from "./CatMark.svelte";
  import { Download, X } from "./icons";

  export let version = "";
  export let notes = "";
  export let url = "";
  export let onLater: () => void = () => {};

  let leaving = false;
  let busy = false;

  $: items = notes
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);

  async function get() {
    if (!url || busy) return;
    busy = true;
    try {
      await openUrl(url);
    } catch {
      /* the browser is on its own */
    }
    busy = false;
    leave();
  }

  function leave() {
    if (leaving) return;
    leaving = true;
    setTimeout(onLater, 140);
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && leave()} />

<div
  class="scrim"
  class:leaving
  role="presentation"
  onclick={(e) => e.target === e.currentTarget && leave()}
>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div class="card" role="dialog" tabindex="-1" aria-labelledby="update-title">
    <button class="close" onclick={leave} aria-label="Dismiss">
      <X size={14} />
    </button>

    <header class="head">
      <CatMark size={44} />
      <div class="id">
        <span class="name">Wagmify</span>
        {#if version}<span class="ver">Version {version}</span>{/if}
      </div>
    </header>

    <h2 id="update-title">Good news! A new update is available.</h2>
    <p class="lead">A newer build than the one you're running. It takes a minute.</p>

    {#if items.length}
      <ul class="notes">
        {#each items as note}
          <li>{note}</li>
        {/each}
      </ul>
    {/if}

    <div class="acts">
      <button class="ghost" onclick={leave}>Later</button>
      <button class="primary" onclick={() => void get()} disabled={busy}>
        <Download size={14} />
        {busy ? "Opening…" : "Update now"}
      </button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: grid;
    place-items: center;
    background:
      radial-gradient(42% 38% at 28% 22%, rgb(139 92 246 / 0.34), transparent 70%),
      radial-gradient(38% 34% at 74% 74%, rgb(56 189 248 / 0.16), transparent 70%),
      rgb(6 5 12 / 0.55);
    backdrop-filter: blur(6px);
    animation: fade 160ms ease;
  }
  .scrim.leaving { animation: fade 140ms ease reverse forwards; }
  @keyframes fade { from { opacity: 0; } to { opacity: 1; } }

  .card {
    position: relative;
    overflow: hidden;
    width: min(420px, calc(100vw - 40px));
    padding: 20px 22px 18px;
    border-radius: 22px;
    background: linear-gradient(
      145deg,
      rgb(255 255 255 / 0.11),
      rgb(255 255 255 / 0.035) 42%,
      rgb(255 255 255 / 0.07)
    );
    border: 1px solid rgb(255 255 255 / 0.14);
    backdrop-filter: blur(28px) saturate(180%);
    -webkit-backdrop-filter: blur(28px) saturate(180%);
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 0.3),
      inset 0 -1px 0 rgb(255 255 255 / 0.06),
      inset 1px 0 0 rgb(255 255 255 / 0.08),
      0 30px 80px -20px rgb(0 0 0 / 0.7),
      0 0 70px -30px rgb(139 92 246 / 0.55);
    animation: rise 190ms cubic-bezier(0.2, 0.7, 0.3, 1);
  }
  @keyframes rise {
    from { transform: translateY(8px) scale(0.985); opacity: 0; }
    to { transform: none; opacity: 1; }
  }

  /* light pooling on the glass, plus a bright rim along the top edge */
  .card::before {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background:
      radial-gradient(120% 80% at 12% -12%, rgb(255 255 255 / 0.22), transparent 55%),
      radial-gradient(80% 60% at 100% 112%, rgb(139 92 246 / 0.2), transparent 60%);
    pointer-events: none;
  }
  .card::after {
    content: "";
    position: absolute;
    top: 0;
    left: 14%;
    right: 14%;
    height: 1px;
    background: linear-gradient(90deg, transparent, rgb(255 255 255 / 0.6), transparent);
    pointer-events: none;
  }

  .card > :global(*) { position: relative; z-index: 1; }

  .close {
    position: absolute;
    top: 12px;
    right: 12px;
    z-index: 2;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 1px solid rgb(255 255 255 / 0.1);
    border-radius: 50%;
    background: rgb(255 255 255 / 0.05);
    color: var(--text-3);
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease, border-color 120ms ease;
  }
  .close:hover {
    background: rgb(255 255 255 / 0.12);
    border-color: rgb(255 255 255 / 0.2);
    color: var(--text);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 11px;
    margin-bottom: 14px;
  }
  .id {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .name {
    font-size: 13px;
    font-weight: 600;
    letter-spacing: -0.01em;
    color: var(--text);
  }
  .ver {
    font-size: 11px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }

  h2 {
    margin: 0;
    font-size: 17px;
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.3;
    color: var(--text);
  }
  .lead {
    margin: 6px 0 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--text-2);
    max-width: 34ch;
  }

  .notes {
    margin: 14px 0 0;
    padding: 12px 0 0;
    list-style: none;
    border-top: 1px solid rgb(255 255 255 / 0.1);
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 104px;
    overflow-y: auto;
  }
  .notes li {
    position: relative;
    padding-left: 14px;
    font-size: 11.5px;
    line-height: 1.5;
    color: var(--text-3);
  }
  .notes li::before {
    content: "";
    position: absolute;
    left: 2px;
    top: 6px;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--accent-2, #b79bff);
    opacity: 0.75;
  }

  .acts {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }
  .ghost,
  .primary {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 32px;
    padding: 0 14px;
    border-radius: 10px;
    font-size: 12px;
    font-weight: 550;
    cursor: pointer;
    transition:
      background 120ms ease,
      border-color 120ms ease,
      color 120ms ease,
      transform 120ms ease,
      filter 120ms ease;
  }
  .ghost {
    border: 1px solid rgb(255 255 255 / 0.12);
    background: rgb(255 255 255 / 0.05);
    color: var(--text-2);
    backdrop-filter: blur(8px);
  }
  .ghost:hover {
    background: rgb(255 255 255 / 0.1);
    border-color: rgb(255 255 255 / 0.2);
    color: var(--text);
  }
  .primary {
    border: 1px solid rgb(255 255 255 / 0.22);
    background: linear-gradient(180deg, rgb(183 155 255 / 0.95), rgb(139 92 246 / 0.92));
    color: #fff;
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 0.35),
      0 8px 22px -10px rgb(139 92 246 / 0.9);
  }
  .primary:hover:not(:disabled) { filter: brightness(1.07); transform: translateY(-1px); }
  .primary:active:not(:disabled) { transform: none; }
  .primary:disabled { opacity: 0.6; cursor: default; }

  .close:focus-visible,
  .ghost:focus-visible,
  .primary:focus-visible {
    outline: 2px solid var(--accent-2, #b79bff);
    outline-offset: 2px;
  }

  @media (prefers-reduced-motion: reduce) {
    .scrim,
    .card { animation: none; }
    .primary:hover:not(:disabled) { transform: none; }
  }
</style>
