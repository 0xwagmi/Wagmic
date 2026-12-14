<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";

  export let version: string;
  export let url: string;
  export let notes: string[];
  export let installers: string[];
  export let pro = false;
  export let onClose: (skip: boolean) => void;

  let dialog: HTMLDialogElement;
  let busy = false;
  let error = "";
  let saved = "";
  let showLink = false;
  let confirmStandard = false;
  let name = "";
  const formats: Record<string, string> = {
    deb: "Debian / Ubuntu (.deb)", rpm: "Fedora / openSUSE (.rpm)",
    AppImage: "Portable (.AppImage)", exe: "Windows (.exe)", dmg: "macOS (.dmg)"
  };
  const extension = (file: string) => file.split(".").pop() ?? "";
  $: ext = extension(name);
  $: instructions = ext === "AppImage" ? "Allow execution in file properties, then open the AppImage."
    : ext === "dmg" ? "Quit Wagmify, open the disk image and drag Wagmify into Applications."
    : ext === "exe" ? "Quit Wagmify and run the saved installer."
    : "Quit Wagmify and open the package with your software installer.";

  onMount(() => {
    name = installers.find(file => file.endsWith(".deb")) ?? installers[0] ?? "";
    dialog.showModal();
    return () => dialog.close();
  });

  async function download() {
    if (!name || busy || (pro && !confirmStandard)) return;
    busy = true;
    error = "";
    try {
      saved = await invoke<string | null>("update_download", { version, name }) ?? "";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function github() {
    showLink = true;
    try { await openUrl(url); }
    catch { error = "Could not open your browser. Copy the release link below."; }
  }
</script>

<dialog bind:this={dialog} aria-labelledby="update-title" oncancel={e => { e.preventDefault(); if (!busy) onClose(false); }}>
  <header>
    <img src="/icon.png" alt="" width="42" height="42" />
    <div>
      <h2 id="update-title">{saved ? "Download verified" : "Wagmify " + version}</h2>
      <small>{saved ? "SHA-256 matches GitHub" : pro ? "Standard edition · not Pro" : "Update available"}</small>
    </div>
    <button class="close" aria-label="Close" disabled={busy} onclick={() => onClose(!!saved)}>×</button>
  </header>

  {#if saved}
    <p role="status">Saved to <strong>{saved}</strong></p>
    <p>{instructions}</p>

  {:else}
    {#if notes.length}
      <ul>{#each notes as note}<li>{note}</li>{/each}</ul>
    {/if}
    {#if pro}
      <label class="warning"><input type="checkbox" bind:checked={confirmStandard} disabled={busy} />
        I understand that installing the standard edition replaces Pro and removes call recording.</label>
    {/if}
    {#if installers.length}
      {#if installers.length > 1}
        <label>Installer
          <select bind:value={name} disabled={busy}>
            {#each installers as file}<option value={file}>{formats[extension(file)] ?? file}</option>{/each}
          </select>
        </label>
        <p>Installed from source? Rebuild with scripts/install.sh instead. A package won’t replace your local copy.</p>
      {/if}
      <p role="status">{busy ? "Choose where to save the file, then wait for verification." : "Download only. You install it when you’re ready."}</p>
    {:else}
      <p>No verified installer is available for this platform yet. Check the release page or try again later.</p>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
    <button class="link" onclick={github} disabled={busy}>View release on GitHub ↗</button>
    {#if showLink}
      <input class="url" aria-label="Release link" readonly value={url} onfocus={e => e.currentTarget.select()} />
    {/if}
  {/if}

  <footer>
    {#if !saved}
      {#if !pro}<button class="skip" disabled={busy} onclick={() => onClose(true)}>Skip version</button>{/if}
      <button disabled={busy} onclick={() => onClose(false)}>Later</button>
      {#if installers.length}
        <button class="primary" disabled={busy || !name || (pro && !confirmStandard)} onclick={download}>
          {busy ? "Downloading…" : "Download " + (ext === "AppImage" ? ext : "." + ext)}
        </button>
      {/if}
    {:else}
      <button class="primary" onclick={() => onClose(true)}>Done</button>
    {/if}
  </footer>
</dialog>

<style>
  dialog { box-sizing:border-box; width:min(440px,94vw); max-height:90vh; overflow:auto; padding:23px;
    color:var(--text); background:var(--panel,#101012); border:1px solid var(--border);
    border-radius:20px; box-shadow:0 25px 75px #0008; margin:auto; font-size:13px; line-height:1.5; }
  dialog::backdrop { background:#0009; backdrop-filter:blur(6px); }
  header,footer,label { display:flex; align-items:center; gap:12px; }
  header { margin-bottom:18px; }
  h2 { margin:0; font-size:18px; letter-spacing:-.03em; }
  small,p,.skip,.close { color:var(--text-2); }
  p { margin:10px 0; overflow-wrap:anywhere; }
  ul { padding-left:18px; margin:0 0 18px; }
  li { margin:6px 0; }
  li::marker,.link { color:var(--accent); }
  footer { justify-content:flex-end; margin-top:20px; gap:8px; flex-wrap:wrap; }
  button,select,.url { color:inherit; font:inherit; padding:8px 12px; border-radius:10px;
    border:1px solid var(--border); background:var(--panel); cursor:pointer; }
  select { flex:1; min-width:0; }
  .url { display:block; box-sizing:border-box; width:100%; margin-top:6px; cursor:text; user-select:text; }
  button:hover:not(:disabled) { border-color:var(--accent); }
  button:disabled,select:disabled { opacity:.55; cursor:default; }
  .link,.skip,.close { background:transparent; border:0; padding:4px 0; }
  .link { color:var(--accent); }
  .skip { margin-right:auto; font-size:12px; }
  .close { margin-left:auto; align-self:flex-start; font-size:22px; line-height:1; padding:3px 6px; }
  .primary { background:var(--accent); color:#100e16; font-weight:600; }
  [role="alert"],.warning { color:var(--warn,#f5b86b); }
  .warning { margin-bottom:16px; }
</style>
