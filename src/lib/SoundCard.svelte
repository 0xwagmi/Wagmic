<script module lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  // A folder may contain thousands of files. Share one observer and limit
  // simultaneous disk probes, including during rapid scrolling/filtering.
  const visible = new Map<Element, (near: boolean) => void>();
  const waiting = new Set<() => Promise<void>>();
  let observer: IntersectionObserver | undefined;
  let running = 0;
  function drain() {
    while (running < 4 && waiting.size) {
      const job = waiting.values().next().value!;
      waiting.delete(job);
      running++;
      void job().finally(() => { running--; drain(); });
    }
  }
</script>

<script lang="ts">
  import { Headphones, ListMusic, Music } from "$lib/icons";

  type Sound = {
    id: string;
    path: string;
    name: string;
    title: string | null;
    artist: string | null;
    ext: string;
    duration_secs: number | null;
    has_cover: boolean;
  };

  export let s: Sound;
  export let play: (s: Sound) => void;
  export let preview: (s: Sound) => void;
  /** play this one as a track, with a queue, instead of layering it */
  export let player: (s: Sound) => void = () => {};
  export let fmtDur: (d: number | null) => string;

  let cover: string | null = null;

  function artwork(node: HTMLElement, initial: string | null) {
    let path = initial;
    let active = false;
    let version = 0;
    let loading = false;
    async function load() {
      const request = version;
      loading = true;
      try {
        const url = await invoke<string | null>("artwork", { path });
        if (active && request === version) cover = url;
      } catch {
        // Leave the music glyph on corrupt or missing art.
      } finally {
        if (request === version) loading = false;
      }
    }
    function toggle(near: boolean) {
      active = near;
      if (near && path && !loading && !cover) {
        waiting.add(load);
        drain();
      } else if (!near) {
        waiting.delete(load);
        cover = null;
      }
    }
    observer ??= new IntersectionObserver(entries => {
      for (const entry of entries) visible.get(entry.target)?.(entry.isIntersecting);
    }, { rootMargin: "240px" });
    visible.set(node, toggle);
    observer.observe(node);
    return {
      update(next: string | null) {
        if (path === next) return;
        version++;
        waiting.delete(load);
        path = next;
        cover = null;
        loading = false;
        toggle(active);
      },
      destroy() {
        toggle(false);
        visible.delete(node);
        observer?.unobserve(node);
      },
    };
  }

  $: label = s.title ?? s.name;
</script>

<div
  class="card"
  use:artwork={s.has_cover ? s.path : null}
  role="button"
  tabindex="0"
  title="Play into the call"
  onclick={() => play(s)}
  onkeydown={(e) => e.key === "Enter" && play(s)}
>
  <button
    class="prev track"
    title="Play as a track: queue, pause, next"
    onclick={(e) => {
      e.stopPropagation();
      player(s);
    }}><ListMusic size={13} /></button
  >
  <button
    class="prev"
    title="Preview locally — not sent to the call"
    onclick={(e) => {
      e.stopPropagation();
      preview(s);
    }}><Headphones size={14} /></button
  >
  <div class="thumb">
    {#if cover}<img src={cover} alt="" />{:else}<Music size={22} />{/if}
  </div>
  <div class="info">
    <span class="name">{label}</span>
    <span class="meta">
      {#if s.artist}{s.artist} · {/if}{s.ext.toUpperCase()}{s.duration_secs != null
        ? " · " + fmtDur(s.duration_secs)
        : ""}
    </span>
  </div>
</div>

<style>
  .card {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    border-radius: 10px;
    color: var(--text);
    cursor: pointer;
    min-height: 64px;
    transition: background-color 0.12s ease;
  }
  :global(.compact) .card {
    min-height: 42px;
    padding: 5px 10px;
    border-radius: 7px;
  }
  :global(.compact) .thumb { width: 32px; height: 32px; border-radius: 6px; }
  :global(.compact) .info {
    flex: 1;
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-right: 66px;
  }
  :global(.compact) .meta { max-width: 42%; font-variant-numeric: tabular-nums; }
  .card:focus-within, .card:hover {
    background: var(--panel-2);
  }
  .card:focus-visible {
    background: var(--panel-2);
    outline: none;
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .thumb {
    width: 46px;
    height: 46px;
    flex: none;
    border-radius: 9px;
    display: grid;
    place-items: center;
    overflow: hidden;
    color: var(--muted);
    background: var(--panel-3);
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    padding-right: 0;
  }
  .card:hover .info, .card:focus-within .info { margin-right: 56px; }
  :global(.compact) .card:is(:hover, :focus-within) .info { margin-right: 0; }
  .name {
    font-size: 13px;
    line-height: 1.25;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    font-size: 11px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .prev {
    position: absolute;
    top: 8px;
    right: 8px;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: var(--panel-3);
    color: var(--text-2);
    cursor: pointer;
    opacity: 0;
    transition:
      opacity 0.12s ease,
      color 0.12s ease;
  }
  .card:hover .prev,
  .card:focus-within .prev {
    opacity: 1;
  }
  .prev:hover {
    color: var(--accent-2);
  }
  /* sits beside the preview button, same hover reveal */
  .prev.track {
    right: 40px;
  }
</style>
