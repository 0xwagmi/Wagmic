<script lang="ts">
  import { onMount } from "svelte";

  export let pane: string;
  export let min = 160;
  export let max = 520;
  // Parent padding plus half the gutter, in pixels.
  export let offset = 0;

  let handle: HTMLDivElement;
  let width = min;
  let limit = max;
  let drag: { id: number; x: number; start: number } | null = null;
  $: storageKey = "sb.pane." + pane;

  function resize(next: number | null) {
    const host = handle.parentElement!;
    if (next === null) host.style.removeProperty("--pane-width");
    else host.style.setProperty("--pane-width", Math.round(Math.max(min, Math.min(limit, next))) + "px");
    width = Math.round(handle.previousElementSibling!.getBoundingClientRect().width);
  }

  function save(reset = false) {
    try {
      if (reset) localStorage.removeItem(storageKey);
      else localStorage.setItem(storageKey, String(width));
    } catch { /* The divider still works if local storage is unavailable. */ }
  }

  onMount(() => {
    const host = handle.parentElement!;
    const sidebar = handle.previousElementSibling!;
    try {
      const stored = Number(localStorage.getItem(storageKey));
      if (stored >= min && stored <= max) resize(stored);
    } catch { /* Keep the layout default. */ }
    const observer = new ResizeObserver(() => {
      if (!host.clientWidth) return; // Online stays mounted while hidden.
      width = Math.round(sidebar.getBoundingClientRect().width);
      limit = Math.max(min, Math.min(max, Math.round(host.clientWidth * .48)));
    });
    observer.observe(host);
    observer.observe(sidebar);
    return () => observer.disconnect();
  });

  function start(e: PointerEvent) {
    if (e.button !== 0 || drag) return;
    handle.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, x: e.clientX, start: width };
  }

  function move(e: PointerEvent) {
    if (drag?.id === e.pointerId) resize(drag.start + e.clientX - drag.x);
  }

  function finish(e: PointerEvent) {
    if (drag?.id !== e.pointerId) return;
    drag = null;
    save();
  }

  function reset() {
    resize(null);
    save(true);
  }

  function key(e: KeyboardEvent) {
    const step = e.shiftKey ? 40 : 10;
    switch (e.key) {
      case "ArrowLeft": resize(width - step); break;
      case "ArrowRight": resize(width + step); break;
      case "Home": resize(min); break;
      case "End": resize(limit); break;
      case "Enter": reset(); return;
      default: return;
    }
    e.preventDefault();
    e.stopPropagation();
    save();
  }
</script>

<!-- A focusable ARIA window splitter uses the separator role for keyboard resizing. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
<div bind:this={handle} class="divider" class:dragging={!!drag}
  style:left="calc(var(--pane-size) + {offset}px)"
  role="separator" aria-orientation="vertical" tabindex="0"
  aria-label="Resize {pane} pane" aria-valuemin={min} aria-valuemax={limit} aria-valuenow={width}
  title="Drag to resize · Double-click to reset"
  onpointerdown={start} onpointermove={move} onlostpointercapture={finish}
  ondblclick={reset} onkeydown={key}></div>

<style>
  .divider {
    position:absolute; inset-block:0; width:10px; transform:translateX(-50%);
    z-index:6; cursor:col-resize; touch-action:none; user-select:none;
    display:grid; place-items:center; outline:none;
  }
  .divider::before {
    content:""; width:3px; height:32px; border-radius:3px;
    background:var(--text-3); opacity:.38;
    transition:height .14s, opacity .14s;
  }
  .divider:is(:hover,:focus-visible,.dragging)::before {
    background:var(--accent); height:100%; opacity:.9;
  }
</style>
