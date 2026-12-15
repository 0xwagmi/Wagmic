<script lang="ts">
  import PaneDivider from "$lib/PaneDivider.svelte";
  import AudioSetup from "$lib/AudioSetup.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { open } from "@tauri-apps/plugin-dialog";
  import SoundCard from "$lib/SoundCard.svelte";
  import Companion from "$lib/Companion.svelte";
  import Import from "$lib/Import.svelte";
  import catSvg from "$lib/assets/cat.svg?raw";
  import Pads from "$lib/Pads.svelte";
  import Select from "$lib/Select.svelte";
  import Settings from "$lib/Settings.svelte";
  import Timeline from "$lib/Timeline.svelte";
  import Online from "$lib/Online.svelte";
  import Update from "$lib/Update.svelte";
  import AudioWaves from "$lib/AudioWaves.svelte";
  import MiniPlayer from "$lib/MiniPlayer.svelte";
  import { readPads, registerHotkeys, padForAccelerator } from "$lib/pads";
  import {
    Mic, Headphones, Square, X, Plus, Repeat, Cog, Volume2, Download, Folder, FolderOpen,
  } from "$lib/icons";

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
  type Folder = {
    name: string;
    path: string;
    children: Folder[];
    sounds: Sound[];
    total_sounds: number;
  };
  type Node = { class: string; name: string; description: string; virtual_mic: boolean };
  type Device = { index: number; name: string; channels: number; rate: number };
  type MicStatus = {
    present: boolean;
    source: string;
    sink: string;
    persistent: boolean;
    can_manage: boolean;
  };
  type Voice = {
    key: string;
    id: number;
    label: string;
    progress: number;
    gain: number;
    looped: boolean;
    route: string;
  };

  const LS_ROOTS = "sb.roots";
  const LS_PREFS = "sb.prefs";

  let roots: string[] = [];
  let folders: Folder[] = [];
  let selected: Folder | null = null;
  let mic: MicStatus | null = null;
  let nodes: Node[] = [];
  let outputs: Device[] = [];
  let inputs: Device[] = [];
  let target = "Soundboard-Sink";
  let monitorOn = false;
  let sidetone = false;
  let deviceBusy = true;
  let outputReady = false;
  let chooseMic = false;
  let chooseMonitor = false;
  let monitorTarget = "";
  let micMix = false;
  let micSource = "";
  let micGain = 1.0;
  let retrigger = "layer";
  // Opt-in: most people use Wagmify for sound, not for a mascot.
  let companion = false;
  let denoise = false;
  // Online mode's personal layer (Last.fm); empty = key-less mode
  const inTauri = "__TAURI_INTERNALS__" in (window as unknown as object);

  // "A new version is out", asked once per launch and shown once per release.
  type Release = { version: string; url: string; notes: string[]; installers: string[] };
  let update: Release | null = null;

  // Discord presence: a toggle, plus the last thing we sent so we only talk to
  // Discord when the story actually changes.
  let discord = false;
  let discordOk = true;
  // A small player for local files: same sounds, but one at a time, with a queue.
  // Kept apart from the soundboard path so layering still works as before.
  let libQueue: Sound[] = [];
  let libIndex = -1;
  let libVoice: number | null = null;
  let libPaused = false;
  /** has the poll actually seen this voice yet? without this, a track is "finished"
      before it starts, and the whole folder gets started in one burst */
  let libSeen = false;

  let onlineApi: {
    toggle: () => Promise<void>;
    stop: () => Promise<void>;
    seek: (fraction: number) => Promise<void>;
    next: () => Promise<void>;
    prev: () => Promise<void>;
  } | null = null;

  let onlineNow: {
    title: string;
    artist: string;
    started: number | null;
    ends: number | null;
    artwork: string | null;
    paused: boolean;
    id: number | null;
    saved: boolean;
    duration: number;
    canPrev: boolean;
    canNext: boolean;
  } | null = null;
  let presenceSent = "";
  let lastfmKey = "";
  let lastfmUser = "";
  let lastfmTag = "";
  let theme = "dark";

  const retriggerOpts = [
    { value: "layer", label: "Layer" },
    { value: "choke", label: "Choke" },
    { value: "toggle", label: "Toggle" },
  ];
  let loop = false;
  let masterGain = 0.85;
  import { Search } from "$lib/icons";
  import LayoutGrid from "lucide-svelte/icons/layout-grid";
  import List from "lucide-svelte/icons/list";

  let search = "";
  let searchInput: HTMLInputElement;
  let libraryPane: HTMLElement;
  const pageSize = 60;
  let cardLimit = pageSize;
  $: resetPage(selected, query);
  function resetPage(_folder: Folder | null, _query: string) {
    cardLimit = pageSize;
    if (libraryPane) libraryPane.scrollTop = 0;
  }
  function loadMore(node: HTMLElement) {
    const observer = new IntersectionObserver(entries => {
      if (entries.some(entry => entry.isIntersecting) && node.isConnected) {
        cardLimit += pageSize;
      }
    }, { root: libraryPane, rootMargin: "320px" });
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }
  let compactLibrary = false;

  function openFolder(folder: Folder | null) {
    selected = folder;
    search = "";
    libraryPane.scrollTop = 0;
  }

  function findSound(e: KeyboardEvent) {
    if (view !== "library" || importOpen || e.defaultPrevented || e.isComposing) return;
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      searchInput.focus();
      searchInput.select();
    }
  }
  let view: "library" | "online" | "pads" | "timeline" | "settings" = "library";
  let voices: Voice[] = [];
  let libRequest = 0;
  let pendingSounds = 0;
  let playbackGeneration = 0;

  // A link can still be resolving after its import dialog is closed.
  function beginLinkPlayback() {
    const run = playbackGeneration;
    pendingSounds++;
    return () => {
      if (run === playbackGeneration) pendingSounds--;
    };
  }
  let libArtwork: string | null = null;
  let importOpen = false;
  let pendingFiles: string[] = [];
  let busy = false;
  let toast = "";
  let toastAction: { label: string; run: () => void } | null = null;
  let poll: ReturnType<typeof setInterval>;

  function flash(msg: string, action: { label: string; run: () => void } | null = null) {
    toast = msg;
    toastAction = action;
    setTimeout(
      () => {
        if (toast === msg) {
          toast = "";
          toastAction = null;
        }
      },
      action ? 9000 : 2500,
    );
  }

  /**
   * What Discord shows, in one place: the track if Online has one, otherwise the
   * pads/library voice count, otherwise that Wagmify is open. It only sends when the
   * text changes, so a paused track does not rewrite the presence on every tick.
   */
  $: if (inTauri) void pushPresence(discord, onlineNow, voices.length);

  // The socket may come up after we ask, or Discord may start later.
  onMount(() => {
    if (!inTauri) return;
    // a slow, quiet check; failures mean nothing and show nothing
    void invoke<Release | null>("update_check")
      .then((u) => {
        if (!u || !u.version) return;
        const skipped = JSON.parse(localStorage.getItem(LS_PREFS) ?? "{}").updateSkipped;
        if (skipped !== u.version) update = u;
      })
      .catch(() => {});

    // arm the hotkeys now, rather than the first time the Pads tab is opened
    void registerHotkeys(readPads());
    // hotkeys and `wagmify --pad N` both land here, on every tab
    void listen<string>("hotkey", (e) => firePadByAccelerator(e.payload));
    void listen<number>("pad", (e) => firePad(e.payload));
    void invoke<number | null>("pending_pad")
      .then((i) => {
        if (i !== null) firePad(i);
      })
      .catch(() => {});

    const t = setInterval(async () => {
      if (!discord) return;
      try {
        discordOk = await invoke<boolean>("presence_connected");
      } catch {
        discordOk = false;
      }
    }, 15000);
    return () => clearInterval(t);
  });

  $: musicId = onlineNow?.id ?? libVoice;
  $: musicVoice = voices.find(v => v.id === musicId);
  $: effects = voices.filter(v => !v.key?.startsWith("timeline:") && v.id !== libVoice && v.id !== onlineNow?.id);

  async function pushPresence(on: boolean, now: typeof onlineNow, voiceCount: number) {
    let details: string | null = null;
    let state = "";
    let started: number | null = null;
    let ends: number | null = null;
    let image: string | null = null;

    if (on) {
      if (now) {
        details = now.title || "Playing music";
        state = now.paused ? "Paused" : now.artist || "Wagmify";
        started = now.started;
        ends = now.ends;
        image = now.artwork;
      } else if (voiceCount > 0) {
        details = "Playing the soundboard";
        state = "Wagmify";
      } else {
        details = "In Wagmify";
        state = "Soundboard";
      }
    }

    const sig = JSON.stringify([details, state, started, ends, image]);
    if (sig === presenceSent) return;
    presenceSent = sig;
    try {
      discordOk = await invoke<boolean>("presence_set", { details, state, started, ends, image });
    } catch {
      discordOk = false;
    }
  }

  const startupOptions = ["Library", "Online", "Pads", "Timeline"]
    .map(label => ({ label, value: label.toLowerCase() }));
  let startup = "library";
  let retryMic = false;
  let retryMonitor = false;
  let healthPending = false;
  let deviceRevision = 0;
  let recoveryAttempt = 0;
  let retryAt = 0;
  const delays = [2000, 5000, 15000];
  $: disconnected = [!outputReady && "Call output", retryMic && "Microphone", retryMonitor && "Monitor"].filter(Boolean).join(", ");

  function scheduleRecovery() {
    recoveryAttempt = 0;
    retryAt = Date.now() + delays[0];
  }

  // Never substitute another microphone. Retry only the chosen endpoints,
  // leaving working streams alone. A manual switch supersedes a stale poll.
  async function checkDevices() {
    if (deviceBusy || healthPending || !inTauri) return;
    healthPending = true;
    const revision = deviceRevision;
    try {
      const health = await invoke<[boolean, boolean, boolean]>("audio_health");
      if (!health || deviceBusy || revision !== deviceRevision) return;
      const [output, input, monitor] = health;
      const lost: string[] = [];
      if (outputReady && !output) {
        outputReady = false;
        lost.push("Call output");
      }
      if (micMix && !input) {
        micMix = sidetone = false;
        retryMic = true;
        lost.push("Microphone");
      }
      if (monitorOn && !monitor) {
        monitorOn = sidetone = false;
        retryMonitor = true;
        lost.push("Monitor");
      }
      if (lost.length) {
        scheduleRecovery();
        flash(lost.join(", ") + " disconnected. Retrying…");
        return;
      }
      if (!disconnected || recoveryAttempt >= delays.length || Date.now() < retryAt) return;
      deviceBusy = true;
      try {
        await refreshDevices().catch(() => {});
        if (!outputReady) await setTarget(target).catch(() => {});
        if (retryMonitor) await setMonitor(true, monitorTarget).catch(() => {});
        if (retryMic && micSource) await setMic(true, micSource).catch(() => {});
        if (outputReady && !retryMonitor && !retryMic) {
          flash("Audio reconnected");
          recoveryAttempt = 0;
        } else {
          recoveryAttempt++;
          retryAt = Date.now() + (delays[recoveryAttempt] ?? 0);
          if (recoveryAttempt === delays.length) flash("Audio device unavailable. Reconnect in Settings.");
        }
      } finally {
        deviceBusy = false;
      }
    } catch {
      // A failed IPC read isn't evidence of a hardware disconnect.
    } finally {
      healthPending = false;
    }
  }
  let settingsPage = "General";
  let secretBusy = true;
  let secretError = "";
  let processing = true;

  // Never scrub a legacy key before the private store acknowledges it.
  async function loadCredentials(legacy = "") {
    secretBusy = true;
    lastfmKey = legacy;
    try {
      const key = await invoke<string | null>("secret_get", { name: "lastfm.key" });
      const user = await invoke<string | null>("secret_get", { name: "lastfm.user" });
      lastfmUser = user ?? lastfmUser;
      lastfmKey = key || legacy;
      if (legacy) {
        if (key && key !== legacy) {
          secretError = "A different key is already stored. Save your preferred key to finish migration.";
          return;
        }
        if (!key) await invoke("secret_set", { name: "lastfm.key", value: legacy });
        const prefs = JSON.parse(localStorage.getItem(LS_PREFS) ?? "{}");
        delete prefs.lastfmKey;
        localStorage.setItem(LS_PREFS, JSON.stringify(prefs));
      }
    } catch {
      secretError = "Could not load or migrate Last.fm. Check storage permissions before saving.";
      flash(secretError);
    } finally {
      secretBusy = false;
    }
  }

  async function saveCredentials(key: string, user: string) {
    if (secretBusy) return false;
    secretBusy = true;
    secretError = "";
    try {
      if (key !== lastfmKey || JSON.parse(localStorage.getItem(LS_PREFS) ?? "{}").lastfmKey) {
        await invoke("secret_set", { name: "lastfm.key", value: key });
        lastfmKey = key;
        const prefs = JSON.parse(localStorage.getItem(LS_PREFS) ?? "{}");
        delete prefs.lastfmKey;
        localStorage.setItem(LS_PREFS, JSON.stringify(prefs));
      }
      if (user !== lastfmUser) {
        await invoke("secret_set", { name: "lastfm.user", value: user });
        lastfmUser = user;
      }
      return savePrefs();
    } catch {
      secretError = "Last.fm changes were not fully saved. Try again.";
      return false;
    } finally {
      secretBusy = false;
    }
  }

  async function changeProcessing(change: () => Promise<void>) {
    if (processing) return;
    processing = true;
    try {
      await change();
      savePrefs();
    } catch (e) {
      flash("Audio processing unchanged: " + String(e));
    } finally {
      processing = false;
    }
  }

  async function reconnect() {
    await refreshDevices();
    const errors: string[] = [];
    scheduleRecovery();
    await setTarget(target).catch(() => errors.push("Output"));
    if (micMix || retryMic) await setMic(true, micSource || preferredSource()).catch(() => errors.push("Microphone"));
    if (monitorOn || retryMonitor) await setMonitor(true, monitorTarget).catch(() => errors.push("Monitor"));
    if (errors.length) flash(errors.join(", ") + " unavailable. Select another device.");
    else flash("Devices refreshed");
  }

  function savePrefs() {
    try {
      localStorage.setItem(
        LS_PREFS,
        JSON.stringify({
          ...JSON.parse(localStorage.getItem(LS_PREFS) ?? "{}"),
          startup, target, monitorOn: monitorOn || retryMonitor, monitorTarget, loop, masterGain, compactLibrary,
          micMix: micMix || retryMic, micSource, micGain, retrigger, theme, companion, denoise,
          lastfmUser, lastfmTag, discord,
        }),
      );
      return true;
    } catch {
      flash("Preferences could not be saved. Check available storage.");
      return false;
    }
  }

  function flatten(fs: Folder[], depth = 0, acc: { f: Folder; depth: number }[] = []) {
    for (const f of fs) {
      acc.push({ f, depth });
      flatten(f.children, depth + 1, acc);
    }
    return acc;
  }

  /** The folder a sound lives in, at any depth; null if it is not in the tree. */
  function folderOf(fs: Folder[], path: string): Folder | null {
    for (const f of fs) {
      if (f.sounds.some((x) => x.path === path)) return f;
      const hit = folderOf(f.children, path);
      if (hit) return hit;
    }
    return null;
  }

  function allSounds(fs: Folder[], acc: Sound[] = []) {
    for (const f of fs) {
      acc.push(...f.sounds);
      allSounds(f.children, acc);
    }
    // two roots can point at the same file after a folder is added twice or a
    // library is moved; keyed lists downstream would then collide
    const seen = new Set<string>();
    return acc.filter((s) => (seen.has(s.path) ? false : (seen.add(s.path), true)));
  }

  function fmtDur(s: number | null) {
    if (s == null) return "";
    const m = Math.floor(s / 60);
    const sec = Math.floor(s % 60);
    return m > 0 ? `${m}:${String(sec).padStart(2, "0")}` : `${s.toFixed(1)}s`;
  }

  function findFolder(fs: Folder[], path: string): Folder | null {
    for (const f of fs) {
      if (f.path === path) return f;
      const hit = findFolder(f.children, path);
      if (hit) return hit;
    }
    return null;
  }

  // Unified endpoints: prefer PipeWire nodes on Linux, else cpal devices.
  type Sink = { name: string; label: string; virtual_mic: boolean };

  // Computed lists (assigned in `$:` below). Declared here so dependencies are
  // explicit — Svelte does not track reads *inside* called functions.
  let sinkList: Sink[] = [];
  let sourceList: Sink[] = [];

  const isCable = (name: string) =>
    /cable|voicemeeter|blackhole|loopback audio|soundflower|virtual audio/i.test(name);

  const computeSinks = (ns: Node[], outs: Device[]): Sink[] =>
    ns.length
      ? ns
          .filter((n) => n.class === "Audio/Sink")
          .map((n) => ({
            name: n.name,
            label:
              n.name === "Soundboard-Sink"
                ? "Soundboard Mic (Discord)"
                : `${n.description || n.name}${n.virtual_mic ? " ★" : ""}`,
            virtual_mic: n.virtual_mic,
          }))
      : outs.map((d) => ({ name: d.name, label: d.name, virtual_mic: isCable(d.name) }));

  const computeSources = (ns: Node[], ins: Device[]): Sink[] =>
    ns.length
      ? ns
          .filter((n) => n.class.startsWith("Audio/Source"))
          .map((n) => ({ name: n.name, label: n.description || n.name, virtual_mic: n.virtual_mic }))
      : ins.map((d) => ({ name: d.name, label: d.name, virtual_mic: false }));

  /** Best guess for the voice source: a processed one (Easy Effects) if present. */
  function preferredSource(): string {
    const ee = sourceList.find(
      (n) => /easy effects/i.test(n.label) || /ee_|easyeffects/i.test(n.name),
    );
    return (ee ?? sourceList[0])?.name ?? "";
  }

  let scanId = 0;
  let restoringLibrary = inTauri;
  async function restoreLibrary() {
    try {
      if (!roots.length) {
        const defaults = await invoke<string[]>("default_roots");
        if (scanId || roots.length) return;
        roots = defaults;
        localStorage.setItem(LS_ROOTS, JSON.stringify(roots));
      }
      if (roots.length) await refreshLibrary(false);
    } catch (e) {
      flash("Could not load library: " + String(e));
    } finally {
      restoringLibrary = false;
    }
  }

  async function refreshLibrary(keepSelection = true) {
    const scan = ++scanId;
    const next = await invoke<Folder[]>("library_scan", { roots });
    if (scan !== scanId) return;
    const prev = selected?.path;
    folders = next;
    selected = (keepSelection && prev && findFolder(folders, prev)) || folders[0] || null;
  }

  // Discovery only: never open a stream or change the user's routing here.
  // Serialize slow native scans, coalescing bursts into one trailing scan.
  let scanning: Promise<void> | undefined;
  let queued: Promise<void> | undefined;
  function scanDevices(): Promise<void> {
    if (scanning) {
      return queued ??= scanning.catch(() => {}).then(() => {
        queued = undefined;
        return scanDevices();
      });
    }
    scanning = invoke<{ outputs: Device[]; inputs: Device[]; nodes: Node[] }>("list_devices")
      .then(d => {
        nodes = d.nodes;
        outputs = d.outputs;
        inputs = d.inputs;
      })
      .finally(() => { scanning = undefined; });
    return scanning;
  }

  async function refreshDevices() {
    const [status] = await Promise.all([invoke<MicStatus>("virtual_mic_status"), scanDevices()]);
    mic = status;
  }

  function discoverDevices() {
    if (inTauri && !document.hidden) void scanDevices().catch(() => {
      // Keep the last good list while the OS is reconfiguring audio.
    });
  }

  onMount(() => {
    if (!inTauri) return;
    const media = navigator.mediaDevices;
    let timer: ReturnType<typeof setTimeout>;
    function scheduleScan() {
      clearTimeout(timer);
      timer = setTimeout(discoverDevices, 500);
    }
    media?.addEventListener("devicechange", scheduleScan);
    window.addEventListener("focus", scheduleScan);
    document.addEventListener("visibilitychange", scheduleScan);
    return () => {
      clearTimeout(timer);
      media?.removeEventListener("devicechange", scheduleScan);
      window.removeEventListener("focus", scheduleScan);
      document.removeEventListener("visibilitychange", scheduleScan);
    };
  });

  async function addFolder() {
    const picked = await open({ directory: true, multiple: true });
    if (!picked) return;
    const list = Array.isArray(picked) ? picked : [picked];
    for (const p of list) if (!roots.includes(p)) roots.push(p);
    localStorage.setItem(LS_ROOTS, JSON.stringify(roots));
    busy = true;
    try {
      await refreshLibrary(false);
      flash(`Added ${list.length} folder${list.length > 1 ? "s" : ""}`);
    } finally {
      busy = false;
    }
  }

  /** Every folder path in the tree — the destinations the import can target. */
  function allFolderPaths(list: Folder[] = folders): string[] {
    const out: string[] = [];
    const walk = (fs: Folder[]) => {
      for (const f of fs) {
        out.push(f.path);
        walk(f.children);
      }
    };
    walk(list);
    return out;
  }

  /** Select `path` after a rescan (the folder objects are rebuilt each scan). */
  function selectFolderPath(path: string) {
    const hit = findFolder(folders, path);
    if (hit) {
      selected = hit;
      search = "";
    }
  }

  /** A finished import: show it right away by opening its folder. */
  function onImported(sound: { path: string; name: string; converted?: boolean }) {
    flash(sound.converted ? `Added ${sound.name} (converted)` : `Added ${sound.name}`);
    const dir = sound.path.replace(/[\\/][^\\/]+$/, "");
    // Importing into a folder that isn't part of the library yet (the default
    // ~/Music/Wagmify, say) would hide the new sound — adopt it as a root.
    if (dir && !roots.some((r) => dir === r || dir.startsWith(r + "/") || dir.startsWith(r + "\\"))) {
      roots = [...roots, dir];
      localStorage.setItem(LS_ROOTS, JSON.stringify(roots));
    }
    void (async () => {
      await refreshLibrary();
      selectFolderPath(dir);
    })();
  }

  async function removeRoot(path: string) {
    roots = roots.filter((r) => r !== path);
    localStorage.setItem(LS_ROOTS, JSON.stringify(roots));
    await refreshLibrary();
  }

  /** Pads are fired from here, not from the grid: a hotkey or a desktop shortcut
      has to work while another tab is showing. */
  function firePad(i: number) {
    const pad = readPads()[i];
    if (pad?.soundPath) void playPath(pad.soundPath, pad.name || "");
  }

  function firePadByAccelerator(accel: string) {
    const i = padForAccelerator(readPads(), accel);
    if (i >= 0) firePad(i);
  }

  async function play(s: Sound) {
    const run = playbackGeneration;
    pendingSounds++;
    try {
      const id = await invoke<number | null>("play_sound", {
        path: s.path,
        gain: 1,
        looped: loop,
        route: monitorOn ? "both" : "mic",
        retrigger,
      });
      if (id == null && retrigger === "toggle") flash(`stopped ${s.name}`);
    } catch (e) {
      if (run !== playbackGeneration) return;
      const msg = String(e);
      // HE-AAC / AAC-Main and friends: the mixer can't decode them, but ffmpeg
      // can re-encode a copy that it can.
      if (/unsupported codec|too complex|unsupported feature|decoder/i.test(msg)) {
        flash(`${s.name} isn't a format Wagmify can decode.`, {
          label: "Convert",
          run: () => void convertAndPlay(s),
        });
      } else {
        flash(msg);
      }
    } finally {
      if (run === playbackGeneration) pendingSounds--;
    }
  }

  /** Re-encode an unplayable library file, then play it. */
  async function convertAndPlay(s: Sound) {
    const run = playbackGeneration;
    pendingSounds++;
    try {
      const got = await invoke<{ path: string; name: string; converted: boolean }>("convert_sound", {
        job: `convert-${s.id}`,
        path: s.path,
      });
      flash(got.converted ? `Converted ${got.name}` : `${got.name} is fine`);
      await refreshLibrary();
      if (run !== playbackGeneration) return;
      await play({ ...s, path: got.path, name: got.name });
    } catch (e) {
      if (run !== playbackGeneration) return;
      flash(String(e));
    } finally {
      if (run === playbackGeneration) pendingSounds--;
    }
  }

  /** Play a sound into the call by path (used by pads / hotkeys). */
  async function playPath(path: string, _label: string) {
    const run = playbackGeneration;
    pendingSounds++;
    try {
      await invoke("play_sound", {
        path,
        gain: 1,
        looped: loop,
        route: monitorOn ? "both" : "mic",
        retrigger,
      });
    } catch (e) {
      if (run !== playbackGeneration) return;
      flash(String(e));
    } finally {
      if (run === playbackGeneration) pendingSounds--;
    }
  }

  /** Play a local sound as a track: the queue is its own folder, never the whole
      library, and never anything the user did not point at. */
  async function playAsTrack(s: Sound) {
    void onlineApi?.stop();
    const folder = folderOf(folders, s.path);
    // one folder only, and only if this sound is really in it
    libQueue = folder?.sounds.length ? folder.sounds : [s];
    libIndex = Math.max(0, libQueue.findIndex((x) => x.path === s.path));
    await playLibAt(libIndex);
  }

  async function playLibAt(i: number) {
    if (i < 0 || i >= libQueue.length) return;
    const request = ++libRequest;
    const previous = libVoice;
    libVoice = null;
    libSeen = false;
    libIndex = i;
    libPaused = false;
    const s = libQueue[i];
    libArtwork = null;
    if (s.has_cover) {
      void invoke<string | null>("artwork", { path: s.path }).then(art => {
        if (request === libRequest) libArtwork = art;
      }).catch(() => {});
    }
    if (previous !== null) await stopVoice(previous);
    if (request !== libRequest) return;
    try {
      const id = await invoke<number | null>("play_sound", {
        path: s.path,
        gain: 1,
        looped: false,
        route: "both", // a track you chose to hear, so both sides
        music: true,
        retrigger: "choke",
      });
      if (request !== libRequest) {
        if (typeof id === "number") void stopVoice(id);
        return;
      }
      if (typeof id === "number") libVoice = id;
      else stopLib();
    } catch (e) {
      if (request !== libRequest) return;
      stopLib();
      flash(String(e));
    }
  }

  async function toggleLibPause() {
    if (libVoice === null) return;
    libPaused = !libPaused;
    try {
      await invoke("pause_voice", { id: libVoice, paused: libPaused });
    } catch {
      libPaused = !libPaused;
    }
  }

  function stopLib() {
    libRequest++;
    libArtwork = null;
    libQueue = [];
    libIndex = -1;
    libPaused = false;
    libSeen = false;
    if (libVoice !== null) {
      void invoke("stop_voice", { id: libVoice }).catch(() => {});
    }
    libVoice = null;
  }

  $: libTrack =
    libIndex >= 0 && libQueue[libIndex]
      ? {
          title: libQueue[libIndex].title ?? libQueue[libIndex].name,
          artist: libQueue[libIndex].artist ?? "",
          artwork: libArtwork,
          duration: libQueue[libIndex].duration_secs ?? 0,
        }
      : null;


  /** Play only to your own output, so the call never hears it. */
  async function preview(s: Sound) {
    const run = playbackGeneration;
    pendingSounds++;
    try {
      if (!monitorOn && !(await changeDevice(() => setMonitor(true, monitorTarget)))) return;
      if (run !== playbackGeneration) return;
      await invoke("play_sound", {
        path: s.path,
        gain: 1,
        looped: false,
        route: "monitor",
      });
    } catch (e) {
      if (run !== playbackGeneration) return;
      flash(String(e));
    } finally {
      if (run === playbackGeneration) pendingSounds--;
    }
  }

  let timeline: Timeline | undefined;
  let timelinePlaying = false;

  async function stopAll() {
    playbackGeneration++;
    pendingSounds = 0;
    // Reset the transport immediately and queue a stop after any pending play.
    timeline?.stop();
    stopLib();
    void onlineApi?.stop();
    await invoke("stop_all");
    void pollVoices();
  }

  async function stopVoice(id: number) {
    await invoke("stop_voice", { id }).catch(() => {});
  }

  async function seekVoice(id: number, position: number) {
    try {
      await invoke("seek_voice", { id, position });
    } catch (e) {
      flash(String(e));
    }
  }

  async function setVoiceGain(id: number, gain: number) {
    try {
      await invoke("set_voice_gain", { id, gain });
    } catch (e) {
      flash(String(e));
    }
  }

  /** Master volume — scales everything at render time (playing sounds, pads,
   *  and timeline clips, including ones that start later). Independent of the
   *  per-voice faders. */
  // Serialize changes and keep only the newest pending slider position.
  let pendingGain: number | null = null;
  let applyingGain = false;
  async function applyMaster(v: number) {
    pendingGain = v;
    if (applyingGain) return;
    applyingGain = true;
    try {
      while (pendingGain !== null) {
        const gain: number = pendingGain;
        pendingGain = null;
        masterGain = await invoke<number>("set_master_gain", { gain }) ?? gain;
      }
      savePrefs();
    } catch (e) {
      pendingGain = null;
      document.querySelectorAll<HTMLInputElement>("input[data-master]").forEach(slider => {
        slider.value = String(masterGain);
      });
      flash("Volume change failed: " + String(e));
    } finally {
      applyingGain = false;
    }
  }

  function setTheme(t: string) {
    theme = t;
    savePrefs();
  }

  async function clearCaches() {
    try {
      await invoke("clear_cache");
    } catch (e) {
      flash(String(e));
    }
  }

  function applyThemeToDom(t: string) {
    if (typeof document !== "undefined") document.documentElement.dataset.theme = t;
  }

  // Never advertise or persist a route until the engine has accepted it.
  async function changeDevice(change: () => Promise<void>) {
    if (deviceBusy) return false;
    deviceBusy = true;
    try {
      await change();
      savePrefs();
      return true;
    } catch (e) {
      flash(String(e));
      return false;
    } finally {
      deviceBusy = false;
    }
  }

  async function setTarget(next: string) {
    deviceRevision++;
    if (sidetone && next && next === monitorTarget) throw new Error("Turn off Hear myself before routing to the monitor device.");
    await invoke("set_output_target", { target: next });
    target = next;
    outputReady = true;
  }

  async function useSoundboardMic() {
    if (!micSink) return;
    if (deviceBusy) throw new Error("Audio devices are still connecting.");
    deviceBusy = true;
    try {
      await setTarget(micSink.name);
      savePrefs();
    } finally {
      deviceBusy = false;
    }
  }

  async function setMonitor(enabled: boolean, next: string) {
    deviceRevision++;
    if (enabled && !monitorOn) chooseMonitor = true;
    const active = await invoke<boolean>("set_monitor", { enabled, target: next || null });
    if (active !== enabled) throw new Error("Monitor unavailable. Check your output device.");
    chooseMonitor = false;
    retryMonitor = false;
    monitorOn = active;
    monitorTarget = next;
    sidetone = false;
  }

  async function setMic(enabled: boolean, source: string) {
    deviceRevision++;
    if (enabled && !micMix) chooseMic = true;
    if (enabled && !source) throw new Error("No microphone available. Connect a microphone and refresh devices.");
    const active = await invoke<boolean>("set_input", { source: enabled ? source : null, gain: micGain });
    if (active !== enabled) throw new Error("Microphone unavailable. Check your input device.");
    chooseMic = false;
    retryMic = false;
    micMix = active;
    micSource = source;
    sidetone = false;
  }

  async function toggleSidetone() {
    if (deviceBusy) return;
    deviceBusy = true;
    try {
      if (!sidetone && monitorTarget && (monitorTarget === target || monitorTarget === mic?.sink)) {
        flash("Choose headphones for Monitor, not the call output.");
        return;
      }
      sidetone = await invoke<boolean>("set_sidetone", { enabled: !sidetone });
    } catch (e) {
      flash(String(e));
    } finally {
      deviceBusy = false;
    }
  }

  async function applyMicGain(input: HTMLInputElement) {
    const value = input.valueAsNumber;
    await changeDevice(async () => {
      micGain = await invoke<number>("set_input_gain", { gain: value });
    });
    input.value = String(micGain);
  }

  async function createMic(inline = false) {
    busy = true;
    try {
      mic = await invoke<MicStatus>("create_virtual_mic");
      await refreshDevices();
      flash("Virtual mic ready");
    } catch (e) {
      if (inline) throw e;
      flash(String(e));
    } finally {
      busy = false;
    }
  }

  async function installMic(inline = false) {
    busy = true;
    try {
      mic = await invoke<MicStatus>("install_virtual_mic");
      await refreshDevices();
      flash("Virtual mic will persist across restarts");
    } catch (e) {
      if (inline) throw e;
      flash(String(e));
    } finally {
      busy = false;
    }
  }

  async function removeMic() {
    busy = true;
    try {
      mic = await invoke<MicStatus>("remove_virtual_mic");
      await refreshDevices();
      flash("Persistent mic removed");
    } catch (e) {
      flash(String(e));
    } finally {
      busy = false;
    }
  }

  async function tone() {
    try {
      await invoke("play_test_tone", { route: monitorOn && !mic?.present ? "monitor" : "mic" });
      flash("Test tone sent");
    } catch (e) {
      flash(String(e));
    }
  }

  // Refresh on track changes too, so a stopped track never lingers as a pad.
  let pollRequest = 0;
  $: if (inTauri) void pollVoices(musicId);

  async function pollVoices(expectedMusic = musicId) {
    const request = ++pollRequest;
    try {
      const active = await invoke<Voice[]>("active_voices");
      if (request !== pollRequest || expectedMusic !== musicId) return;
      if (active.length || voices.length) voices = active;
    } catch {
      return;
    }
    // a local track ends when its voice disappears — but only after it appeared
    if (libVoice !== null) {
      if (voices.some((v) => v.id === libVoice)) {
        libSeen = true;
      } else if (libSeen) {
        libSeen = false;
        libVoice = null;
        if (libIndex + 1 < libQueue.length) void playLibAt(libIndex + 1);
        else stopLib();
      }
    }
  }

  onMount(() => {
    let disposed = false;
    let healthTimer: ReturnType<typeof setInterval>;
    void (async () => {
    let restoreMonitor = false;
    let restoreMic = false;
    let legacy = "";
    const storedPrefs = localStorage.getItem(LS_PREFS);
    if (storedPrefs) {
      try {
        const p = JSON.parse(storedPrefs);
        if (startupOptions.some(option => option.value === p.startup)) {
          startup = p.startup;
          view = p.startup;
        }
        target = p.target ?? target;
        restoreMonitor = p.monitorOn === true;
        monitorTarget = p.monitorTarget ?? monitorTarget;
        loop = p.loop ?? loop;
        compactLibrary = p.compactLibrary === true;
        masterGain = p.masterGain ?? masterGain;
        restoreMic = p.micMix === true;
        micSource = p.micSource ?? micSource;
        micGain = p.micGain ?? micGain;
        retrigger = p.retrigger ?? retrigger;
        theme = p.theme ?? theme;
        companion = p.companion === true;
        denoise = p.denoise ?? denoise;
        discord = p.discord ?? discord;
        lastfmUser = p.lastfmUser ?? lastfmUser;
        lastfmTag = p.lastfmTag ?? lastfmTag;
        if (typeof p.lastfmKey === "string") legacy = p.lastfmKey;
      } catch {
        /* ignore */
      }
    }
    const stored = localStorage.getItem(LS_ROOTS);
    if (stored) {
      try {
        roots = JSON.parse(stored);
      } catch {
        /* ignore */
      }
    }
    if (inTauri) void restoreLibrary();
    void loadCredentials(legacy);
    if (denoise) {
      try {
        await invoke("set_denoise", { on: true });
      } catch (e) {
        denoise = false;
        flash("Noise reduction unavailable: " + String(e));
      }
    }
    processing = false;
    // Master volume lives in the mixer (render time), so seed it from prefs.
    try {
      await invoke("set_master_gain", { gain: masterGain });
    } catch {
      /* engine not ready yet; the slider will push it */
    }
    try {
      await refreshDevices();
      await setTarget(target).catch(() => { outputReady = false; });
      const failures: string[] = [];
      if (restoreMic) {
        await setMic(true, micSource || preferredSource()).catch(() => { retryMic = true; failures.push("Microphone"); });
      }
      if (restoreMonitor) {
        await setMonitor(true, monitorTarget).catch(() => { retryMonitor = true; failures.push("Monitor"); });
      }
      if (failures.length) flash(failures.join(" and ") + " unavailable. Check your devices and try again.");
    } catch (e) {
      flash(String(e));
    } finally {
      deviceBusy = false;
    }
    if (disposed) return;
    scheduleRecovery();
    healthTimer = setInterval(checkDevices, 1000);
    poll = setInterval(pollVoices, 400);
    })();
    // Dropping files on the window opens the import panel with those files.
    let unlisten: (() => void) | undefined;
    void (async () => {
      try {
        const { getCurrentWebview } = await import("@tauri-apps/api/webview");
        unlisten = await getCurrentWebview().onDragDropEvent((ev) => {
          if (ev.payload.type !== "drop") return;
          const paths = ev.payload.paths ?? [];
          if (!paths.length) return;
          pendingFiles = paths;
          importOpen = true;
        });
      } catch {
        /* not running inside Tauri (plain browser preview) */
      }
    })();
    return () => {
      disposed = true;
      clearInterval(healthTimer);
      clearInterval(poll);
      unlisten?.();
    };
  });

  $: allLibSounds = allSounds(folders);
  $: navItems = flatten(folders);
  $: sinkList = computeSinks(nodes, outputs);
  $: sourceList = computeSources(nodes, inputs);
  $: targetSink = sinkList.find((s) => s.name === target);
  $: micSink = sinkList.find(s => s.name === mic?.sink);
  $: targetOk = outputReady && !!targetSink && (targetSink.virtual_mic || targetSink.name === mic?.sink);
  $: sinkOpts = [
    { value: "", label: "default sink" },
    ...sinkList.map((s) => ({ value: s.name, label: s.label })),
  ];
  $: monitorOpts = [
    { value: "", label: "default output" },
    ...sinkList.map((s) => ({ value: s.name, label: s.label })),
  ];
  $: sourceOpts = [
    { value: "", label: "choose source…" },
    ...sourceList.map((s) => ({ value: s.name, label: s.label })),
  ];
  $: applyThemeToDom(theme);
  $: query = search.trim().toLowerCase();
  $: searchHits = query
    ? allLibSounds.filter((s) => s.name.toLowerCase().includes(query) || s.ext.includes(query))
    : [];
</script>

<svelte:window onkeydown={findSound} />

<main class:music={!!(libTrack || onlineNow)} class:effects={!!effects.length}>
  <header class="topbar">
    <div class="brand">
      <img class="logo" src="/icon.png" alt="Wagmify" />
      <div class="titles">
        <strong>Wagmify</strong>
        <AudioSetup {mic} routed={targetOk} {busy}
          output={targetSink?.label ?? "System default"}
          destination={micSink?.label ?? ""}
          refresh={refreshDevices} connect={useSoundboardMic}
          create={() => createMic(true)} install={() => installMic(true)} />
      </div>
    </div>

    <div class="views" role="group" aria-label="Workspace">
      <button class="ghost" class:on={view === "library"} onclick={() => (view = "library")}
        >Library</button
      >
      <button class="ghost" class:on={view === "online"} onclick={() => (view = "online")}
        >Online</button
      >
      <button class="ghost" class:on={view === "pads"} onclick={() => (view = "pads")}>Pads</button>
      <button class="ghost" class:on={view === "timeline"} onclick={() => (view = "timeline")}
        >Timeline</button
      >
      <button
        class="ghost"
        class:on={view === "settings"}
        onclick={() => (view = "settings")}
        title="Settings"
        aria-label="Settings"><Cog size={14} /></button
      >
    </div>

    <div class="controls">
      <label class="seg">
        Send to
        <Select
          value={outputReady ? target : ""}
          options={sinkOpts} refreshOptions={discoverDevices}
          onchange={(v) => {
            void changeDevice(() => setTarget(v));
          }}
          title="Where soundboard audio is sent (your virtual mic)"
        />
      </label>

      <button class="ghost" class:on={monitorOn} class:offline={retryMonitor} aria-pressed={monitorOn} disabled={deviceBusy} onclick={() => changeDevice(() => setMonitor(!monitorOn, monitorTarget))} title="Hear the mix yourself">
        <Headphones size={14} /> Monitor
      </button>
      {#if monitorOn || chooseMonitor}
        <Select
          value={monitorOn ? monitorTarget : ""}
          placeholder="Choose output"
          options={monitorOpts} refreshOptions={discoverDevices}
          onchange={(v) => {
            void changeDevice(() => setMonitor(true, v));
          }}
          title="Monitor device"
          width="165px"
        />
      {/if}

      <button class="ghost" class:on={micMix} class:offline={retryMic} aria-pressed={micMix} disabled={deviceBusy} onclick={() => changeDevice(() => setMic(!micMix, micSource || preferredSource()))} title="Mix your microphone into the virtual mic (talk + play sounds at once)">
        <Mic size={14} /> Mic
      </button>
      {#if micMix || chooseMic}
        <Select
          value={micMix ? micSource : ""}
          options={sourceOpts} refreshOptions={discoverDevices}
          onchange={(v) => {
            void changeDevice(() => setMic(!!v, v));
          }}
          title="Voice source"
          width="185px"
        />
      {/if}
      {#if micMix}
        <label class="seg" title="Microphone level">
          <Mic size={14} />
          <input
            type="range"
            min="0"
            max="2"
            step="0.01"
            disabled={deviceBusy}
            value={micGain}
            onchange={(e) => applyMicGain(e.currentTarget)}
          />
        </label>
      {/if}

      {#if monitorOn && micMix}
        <button class="ghost" class:on={sidetone} aria-pressed={sidetone}
          disabled={deviceBusy} onclick={toggleSidetone}
          title="Include your voice in Monitor. Use headphones to avoid feedback.">
          Hear myself
        </button>
      {/if}
      {#if inTauri}<AudioWaves voice={micMix} playing={timelinePlaying || voices.length > 0} />{/if}

      <label class="seg" title="Master volume — all soundboard sounds">
        <Volume2 size={15} />
        <input
          type="range"
          min="0"
          max="1"
          step="0.01"
          data-master value={masterGain}
          oninput={(e) => applyMaster(Number(e.currentTarget.value))}
        />
      </label>

      <button class="ghost" class:on={loop} aria-pressed={loop} onclick={() => { loop = !loop; savePrefs(); }} title="Loop played sounds" aria-label="Loop">
        <Repeat size={15} />
      </button>
      <Select
        value={retrigger}
        options={retriggerOpts}
        onchange={(v) => {
          retrigger = v;
          savePrefs();
        }}
        title="What happens when you trigger the same sound again: Layer / Choke (restart) / Toggle (play-stop)"
        width="116px"
      />
      <button class="ghost" onclick={tone}>Test tone</button>
      <button class="stop" onclick={stopAll} disabled={!pendingSounds && !voices.length && !libTrack && !onlineNow && !(view === "timeline" && timelinePlaying)}><Square size={12} fill="currentColor" /> Stop all</button>
    </div>
  </header>

  <!-- Online stays mounted and is only hidden: unmounting it lost the queue,
       the playing row and auto-advance while the audio kept playing -->
  <div class="online-host" class:off={view !== "online"}>
    <Online
      lfKey={lastfmKey} lfUser={lastfmUser}
      onSettings={() => { settingsPage = "Integrations"; view = "settings"; }}
      onChanged={() => void refreshLibrary()}
      onStart={stopLib}
      onNowPlaying={(n) => (onlineNow = n)}
      onApi={(api) => (onlineApi = api)}
    />
  </div>

  {#if view === "library"}
  <div class="layout">
    <aside class="sidebar">
      <div class="side-head">
        <span>Folders</span>
        <button class="primary sm" onclick={() => (importOpen = true)} title="Add sounds from a file or link">
          <Download size={13} /> Import
        </button>
        <button class="link" onclick={addFolder} title="Add a folder to the library">
          <Plus size={13} /> Folder
        </button>
      </div>
      {#if !navItems.length}
        <p class="muted pad">No folders added</p>
      {/if}
      {#each navItems as item}
        <div class="nav" class:active={!search.trim() && selected?.path === item.f.path}>
          <button
            class="folder-link"
            style="padding-left: {10 + item.depth * 14}px"
            title={item.f.path}
            aria-current={!search.trim() && selected?.path === item.f.path ? "true" : undefined}
            onclick={() => openFolder(item.f)}
          >
            <span class="nav-name">
              {#if selected?.path === item.f.path}
                <FolderOpen size={13} />
              {:else}
                <Folder size={13} />
              {/if}
              <span class="nav-text">{item.f.name}</span>
            </span>
            <span class="count">{item.f.total_sounds}</span>
          </button>
          {#if item.depth === 0}
            <button
              class="x"
              title="Remove folder from library"
              aria-label={"Remove " + item.f.name + " from library"}
              onclick={() => removeRoot(item.f.path)}><X size={13} /></button>
          {/if}
        </div>
      {/each}
    </aside>
    <PaneDivider pane="Folders" />

    <section class="content" bind:this={libraryPane} class:compact={compactLibrary}>
      <div class="content-head">
        <div class="heading">
          <h2>{search.trim() ? "Search results" : selected?.name ?? "Library"}</h2>
          {#if selected || search.trim()}
            {@const count = search.trim() ? searchHits.length : selected?.sounds.length ?? 0}
            <span aria-live="polite">{count} sound{count === 1 ? "" : "s"}</span>
          {/if}
        </div>
        <div class="finder">
          <Search size={15} />
          <input class="search" aria-label="Search all sounds" placeholder="Search all sounds"
            aria-keyshortcuts="Control+f Meta+f" bind:this={searchInput} bind:value={search}
            oninput={() => libraryPane.scrollTop = 0}
            onkeydown={(e) => {
              if (e.key === "Escape" && !e.isComposing) openFolder(selected);
            }} />
          {#if search}
            <button class="x" aria-label="Clear search" onclick={() => { openFolder(selected); searchInput.focus(); }}>
              <X size={15} />
            </button>
          {:else}
            <kbd>{typeof navigator !== "undefined" && /Mac/.test(navigator.platform) ? "⌘F" : "Ctrl F"}</kbd>
          {/if}
        </div>
        <div class="density" role="group" aria-label="Library layout">
          {#each [false, true] as list}
            <button class="ghost" class:on={compactLibrary === list} aria-pressed={compactLibrary === list}
              title={list ? "Compact list" : "Grid"} aria-label={list ? "Compact list" : "Grid"}
              onclick={() => { compactLibrary = list; savePrefs(); }}>
              {#if list}<List size={16} />{:else}<LayoutGrid size={16} />{/if}
            </button>
          {/each}
        </div>
      </div>

      {#if search.trim()}
        {#if !searchHits.length}
          <div class="empty-state">
            <strong>No matching sounds</strong>
            <button class="link" onclick={() => { openFolder(selected); searchInput.focus(); }}>Clear search</button>
          </div>
        {/if}
        <div class="grid">
          {#each searchHits.slice(0, cardLimit) as s (s.id)}
            <SoundCard {s} {play} {preview} {fmtDur} player={playAsTrack} />
          {/each}
        </div>
        {#if searchHits.length > cardLimit}
          {#key cardLimit}
            <button class="ghost" use:loadMore onclick={() => cardLimit += pageSize}>Show more sounds</button>
          {/key}
        {/if}
      {:else if selected}
        {#if selected.children.length}
          <h3>Folders</h3>
          <div class="chips">
            {#each selected.children as c (c.path)}
              <button class="chip" onclick={() => openFolder(c)}>
                <Folder size={12} /> {c.name} <span class="count">{c.total_sounds}</span>
              </button>
            {/each}
          </div>
        {/if}

        {#if selected.children.length && selected.sounds.length}<h3>Sounds</h3>{/if}
        {#if !selected.sounds.length}
          <div class="empty-state">
            <div class="art">{@html catSvg}</div>
            <p>No audio files in this folder.</p>
            <button class="ghost" onclick={() => (importOpen = true)}>Import sounds</button>
          </div>
        {/if}
        <div class="grid">
          {#each selected.sounds.slice(0, cardLimit) as s (s.id)}
            <SoundCard {s} {play} {preview} {fmtDur} player={playAsTrack} />
          {/each}
        </div>
        {#if selected.sounds.length > cardLimit}
          {#key cardLimit}
            <button class="ghost" use:loadMore onclick={() => cardLimit += pageSize}>Show more sounds</button>
          {/key}
        {/if}
      {:else if restoringLibrary}
        <div class="empty-state" role="status">Loading library…</div>
      {:else}
        <div class="empty-state">
          <div class="art">{@html catSvg}</div>
          <strong>Add your first sounds</strong>
          <p>Choose a folder of audio files or import a sound from a link.</p>
          <div class="chips">
            <button class="primary" onclick={addFolder}><Folder size={15} /> Add folder</button>
            <button class="ghost" onclick={() => (importOpen = true)}><Download size={15} /> Import</button>
          </div>
        </div>
      {/if}
    </section>
  </div>
  {:else if view === "online"}
      <!-- Online is mounted above and only hidden, never unmounted -->
  {:else if view === "pads"}
    <Pads sounds={allLibSounds} play={playPath} />
  {:else if view === "timeline"}
    <Timeline bind:this={timeline} bind:playing={timelinePlaying} sounds={allLibSounds} />
  {:else}
    <Settings
      {theme}
      onTheme={setTheme}
      onClearCache={clearCaches}
      {mic}
      micBusy={busy}
      onInstallMic={installMic}
      onRemoveMic={removeMic}
      {companion}
      {discord}
      {discordOk}
      onDiscord={(v) => {
        discord = v;
        savePrefs();
      }}
      onCompanion={(v) => {
        companion = v;
        savePrefs();
      }}
      {lastfmKey}
      {lastfmUser}
      onLastfm={saveCredentials}
      {denoise}
      onDenoise={v => changeProcessing(async () => {
        await invoke("set_denoise", { on: v });
        denoise = v;
      })}
      bind:page={settingsPage} {processing} {secretBusy} {secretError}
      onPads={() => (view = "pads")}
      onUpdate={async () => {
        const result = await invoke<Release | null>("update_check");
        if (result) update = result;
        else flash("No newer release found");
      }}
    >
      <div slot="startup" class="pref">
        Open Wagmify to
        <Select title="Startup tab" options={startupOptions} value={startup} width="155px"
          onchange={v => { startup = v; savePrefs(); }} />
      </div>
      <div slot="general">
        <button class="pref" role="switch" aria-checked={compactLibrary}
          onclick={() => { compactLibrary = !compactLibrary; savePrefs(); }}>
          Compact library rows<i></i>
        </button>
      </div>
      <div slot="audio">
        {#if disconnected}
          <div class="pref offline" role="status">{disconnected} · {deviceBusy ? "Connecting…" : recoveryAttempt < delays.length ? "Waiting to reconnect" : "Disconnected"}</div>
        {/if}
        {#if retryMonitor}
          <button class="ghost" disabled={deviceBusy} onclick={() => changeDevice(() => setMonitor(false, monitorTarget))}>Keep monitor off</button>
        {/if}
        <div class="pref">Call output
          <Select title="Call output" options={sinkOpts} refreshOptions={discoverDevices} value={outputReady ? target : ""} width="210px" onchange={v => changeDevice(() => setTarget(v))} />
        </div>
        <button class="pref" disabled={deviceBusy} role="switch" aria-checked={monitorOn}
          onclick={() => changeDevice(() => setMonitor(!monitorOn, monitorTarget))}>Monitor playback<i></i></button>
        <div class="pref">Headphones
          <Select title="Headphones"  options={monitorOpts} refreshOptions={discoverDevices} value={monitorTarget} width="210px" onchange={v => changeDevice(() => setMonitor(true, v))} />
        </div>
        <div class="pref">
          <button class="ghost" disabled={deviceBusy} onclick={() => changeDevice(reconnect)}>Reconnect devices</button>
          <button class="ghost" disabled={!monitorOn} onclick={() => invoke("play_test_tone", {route:"monitor", ms:400}).catch(e => flash(String(e)))}>Test headphones</button>
        </div>
      </div>
      <div slot="input">
        {#if retryMic}
          <div class="pref offline" role="status">Microphone disconnected
            <button class="ghost" disabled={deviceBusy} onclick={() => changeDevice(() => setMic(false, micSource))}>Keep mic off</button>
          </div>
        {/if}
        <button class="pref" disabled={deviceBusy} role="switch" aria-checked={micMix}
          onclick={() => changeDevice(() => setMic(!micMix, micSource || preferredSource()))}>Mix microphone into call<i></i></button>
        <div class="pref">Input device
          <Select title="Input device"  options={sourceOpts} refreshOptions={discoverDevices} value={micSource} width="210px" onchange={v => changeDevice(() => setMic(!!v, v))} />
        </div>
        <label class="pref">Input gain
          <input disabled={deviceBusy || !micMix} type="range" min="0" max="2" step=".01" value={micGain}
            onchange={e => applyMicGain(e.currentTarget)} />{Math.round(micGain * 100)}%
        </label>
        <button class="pref" role="switch" aria-checked={sidetone} disabled={deviceBusy || !monitorOn || !micMix}
          onclick={toggleSidetone}>Hear myself in headphones<i></i></button>
        {#if !monitorOn || !micMix}<small>Enable Monitor playback and microphone mixing to hear yourself.</small>{/if}
      </div>
      <div slot="playback">
        <label class="pref">Master volume
          <input type="range" min="0" max="1" step=".01" data-master value={masterGain}
            oninput={e => applyMaster(+e.currentTarget.value)} />{Math.round(masterGain * 100)}%
        </label>
        <button class="pref" role="switch" aria-checked={loop}
          onclick={() => { loop = !loop; savePrefs(); }}>Loop sounds<i></i></button>
        <div class="pref">Triggering the same sound
          <Select title="Triggering the same sound"  options={retriggerOpts} value={retrigger} width="128px" onchange={v => { retrigger = v; savePrefs(); }} />
        </div>
      </div>
    </Settings>
  {/if}

  {#if companion}
    <Companion
      playing={voices.length > 0}
      empty={!allLibSounds.length}
      message={toast}
      action={toastAction}
      onAction={() => {
        toast = "";
        toastAction = null;
      }}
    />
  {/if}


  {#if update}
    <Update
      version={update.version}
      notes={update.notes}
      url={update.url}
      installers={update.installers}
      onClose={(skip) => {
        if (skip) {
          try {
            const prefs = JSON.parse(localStorage.getItem(LS_PREFS) ?? "{}");
            localStorage.setItem(LS_PREFS, JSON.stringify({ ...prefs, updateSkipped: update?.version }));
          } catch { flash("Could not save your update preference."); }
        }
        update = null;
      }}
    />
  {/if}

  {#if importOpen}
    <Import
      beginPlayback={beginLinkPlayback}
      dest={selected?.path ?? roots[0] ?? ""}
      folders={allFolderPaths()}
      bind:pending={pendingFiles}
      onConsumed={() => (pendingFiles = [])}
      onDone={onImported}
      onClose={() => (importOpen = false)}
    />
  {/if}

  <MiniPlayer
    track={onlineNow ?? libTrack}
    source={onlineNow ? "Online" : "Library"}
    voice={musicVoice}
    {effects} {stopVoice} {seekVoice} {setVoiceGain}
    paused={onlineNow?.paused ?? libPaused}
    onToggle={() => onlineNow ? void onlineApi?.toggle() : void toggleLibPause()}
    onStop={() => onlineNow ? void onlineApi?.stop() : stopLib()}
    onSeek={(f) => {
      if (onlineNow) void onlineApi?.seek(f);
      else if (libVoice !== null) void seekVoice(libVoice, f);
    }}
    onOpen={() => (view = onlineNow ? "online" : "library")}
    onPrev={onlineNow
      ? onlineNow.canPrev ? () => void onlineApi?.prev() : null
      : libIndex > 0 ? () => void playLibAt(libIndex - 1) : null}
    onNext={onlineNow
      ? onlineNow.canNext ? () => void onlineApi?.next() : null
      : libIndex + 1 < libQueue.length ? () => void playLibAt(libIndex + 1) : null}
  />

    {#if toast}
      <span class="toast" role="status">
        {toast}
        {#if toastAction}
          <button
            class="toast-act"
            onclick={() => {
              const a = toastAction;
              toast = "";
              toastAction = null;
              a?.run();
            }}>{toastAction.label}</button
          >
        {/if}
      </span>
    {/if}
</main>

<style>
  .pref {
    display:flex; width:100%; min-height:45px; align-items:center; gap:12px;
    justify-content:space-between; background:none; color:var(--text);
    padding:6px 0; border:none; font:inherit; font-size:13px;
  }
  .pref.offline, button.ghost.offline { color: #efbd7d; }
  .pref + .pref { border-top:1px solid var(--border); }
  .pref input { margin-left:auto; width:min(38%,180px); accent-color:var(--accent); }
  .pref:disabled { opacity:.5; }
  button.pref { cursor:pointer; }
  .pref i { width:32px; height:18px; background:#ffffff30; border-radius:12px; }
  .pref i::after { content:""; display:block; margin:2px; border-radius:50%; background:white; width:14px; height:14px; transition:transform .15s; }
  .pref[aria-checked=true] i { background:var(--accent); }
  .pref[aria-checked=true] i::after { transform:translateX(14px); }

  /* contents = the child lays out exactly as before; off = gone but alive */
  .online-host { display: contents; }
  .online-host.off { display: none; }
  :global(:root) {
    --bg: #0e0b16;
    --panel: #171226;
    --panel-2: #1f1833;
    --panel-3: #271f3d;
    --border: #332a4d;
    --text: #ece9f7;
    --text-2: #c9c3de;
    --muted: #9a93b5;
    --accent: #8b5cf6;
    --accent-2: #b79bff;
    --accent-dim: #2e2350;
    --accent-ring: rgba(139, 92, 246, 0.35);
    --ok: #7ddca0;
    --danger: #e0565b;
      /* referenced by components; without them a colour resolves to nothing */
      --text-3: #8f88ab;
      --line: rgb(255 255 255 / 0.07);
      --panel-1: #140f20;
      --panel-4: #2f2549;
      --accent-line: rgb(139 92 246 / 0.45);
      --warn: #d8a13a;
  }
  :global(svg.lucide) { vertical-align: -0.15em; }
  :global(:root[data-theme="dark"]) {
    --bg: #000000;
    --panel: #08070c;
    --panel-2: #100e18;
    --panel-3: #191524;
    --border: #282433;
    --text: #e7e9ea;
    --text-2: #c7cbd0;
    --muted: #9691a4;
    /* keep the Wagmify violet accent instead of X blue */
    --accent: #8b5cf6;
    --accent-2: #b79bff;
    --accent-dim: #2e2350;
    --accent-ring: rgba(139, 92, 246, 0.35);
    --ok: #00ba7c;
    --danger: #f4212e;
    --text-3: #8b9096;
    --line: rgb(255 255 255 / 0.07);
    --panel-1: #050408;
    --panel-4: #211c2d;
    --accent-line: rgb(139 92 246 / 0.45);
    --warn: #d8a13a;
  }
  :global(body) {
    margin: 0;
    height: 100vh;
    overflow: hidden;
    font-family: system-ui, -apple-system, "Segoe UI", sans-serif;
    background: var(--bg);
    color: var(--text);
  }
  main { display: flex; flex-direction: column; height: 100vh; }
  main.effects { --dock-clearance: 58px; }
  main.music { --dock-clearance: 92px; }
  @media (max-width: 560px) { main.music { --dock-clearance: 136px; } }

  .topbar {
    display: flex; align-items: center; gap: 14px; flex-wrap: wrap;
    padding: 10px 16px; background: var(--panel); border-bottom: 1px solid var(--border);
  }
  .brand { display: flex; align-items: center; gap: 10px; }
  .brand .logo { width: 40px; height: 40px; border-radius: 11px; display: block; }
  .brand .titles { display: flex; flex-direction: column; line-height: 1.15; }
  .brand strong { font-size: 14px; letter-spacing: 0.01em; }
  .views, .density {
    display: flex; gap: 2px; align-items: center;
    border: 1px solid var(--line); border-radius: 10px;
    background: linear-gradient(170deg, rgb(183 155 255 / 6%), transparent), var(--bg);
    box-shadow: inset 0 1px rgb(255 255 255 / 5%);
    padding: 3px;
  }
  .views button.ghost, .density button.ghost {
    border-radius: 7px; display: inline-flex; align-items: center;
    justify-content: center; height: 28px; border: 0;
  }
  .views button.ghost:hover, .density button.ghost:hover { background: var(--panel-2); }
  .views button.ghost.on, .density button.ghost.on {
    background: linear-gradient(180deg, rgb(183 155 255 / 25%), rgb(139 92 246 / 12%));
    box-shadow: inset 0 1px rgb(255 255 255 / 16%), inset 0 0 0 1px rgb(183 155 255 / 16%);
    color: var(--text);
  }
  .density button.ghost { width: 30px; padding: 0; }
  @media (max-width: 1480px) {
    .topbar { row-gap: 8px; }
    .topbar .controls {
      flex-basis: 100%; border-top: 1px solid var(--line); padding-top: 8px;
    }
    .controls .stop { margin-left: auto; }
  }
  main :global(button:focus-visible), main :global(input[type="range"]:focus-visible) {
    outline: 2px solid var(--accent-2); outline-offset: 1px;
  }
  .views button { padding: 5px 10px; font-size: 12px; }
  .controls { margin-left: auto; display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .seg { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--muted); }
  .search {
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 6px 10px;
  }
  input[type="range"] {
    width: 82px;
    height: 4px;
    appearance: none;
    -webkit-appearance: none;
    background: var(--border);
    border-radius: 2px;
    outline: none;
  }
  input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    -webkit-appearance: none;
    width: 13px;
    height: 13px;
    border-radius: 50%;
    background: var(--accent-2);
    cursor: pointer;
  }

  /* Default buttons are neutral surfaces. The accent is for state and for the one
     primary action, not for every button on screen. */
  button {
    background: var(--panel-3);
    color: #fff; border: 0; border-radius: 9px;
    padding: 7px 12px; font-size: 13px; cursor: pointer;
    transition: filter .15s ease;
  }
  button:hover:not(:disabled) { filter: brightness(1.08); }
  button:disabled { opacity: .45; cursor: default; }
  button.ghost { background: transparent; border-color: transparent; color: var(--text-2); }
  /* an active toggle is a state, so it gets a tint and a hairline -- not a slab */
  button.ghost.on {
    background: var(--accent-dim);
    border-color: rgb(139 123 255 / 0.45);
    color: var(--accent-2);
  }
  button.primary {
    background: var(--accent-2);
    border-color: transparent;
    color: var(--bg);
    font-weight: 600;
  }
  button.stop { background: var(--danger); }
  button.link { background: none; border-color: transparent; color: var(--accent-2); padding: 0; }
  button.sm { padding: 3px 9px; font-size: 11.5px; border-radius: 7px; display: inline-flex; align-items: center; gap: 5px; }
  button.x { background: none; color: var(--muted); padding: 0 4px; }

  .layout {
    position: relative; flex: 1; display: flex; min-height: 0;
    --pane-size: clamp(160px, var(--pane-width, 222px), 48vw);
  }
  .sidebar {
    width: var(--pane-size); box-sizing: border-box; flex: none; overflow-y: auto;
    padding: 16px 0; background: var(--bg);
    border-right: 1px solid var(--line);
  }
  .side-head {
    flex-wrap: wrap; row-gap: 8px;
    display: flex; justify-content: space-between; align-items: center;
    padding: 4px 12px 10px; font-size: 11px; letter-spacing: .08em;
    text-transform: uppercase; color: var(--muted);
  }
  .nav {
    display: flex;
    align-items: center;
    margin: 2px 8px;
    border-radius: 9px;
    font-size: 12.5px;
    color: var(--text-2);
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }
  .nav:hover { background: var(--panel-2); color: var(--text); }
  .nav.active { background: var(--accent-dim); color: var(--text); }
  button.folder-link {
    flex: 1; min-width: 0; display: flex; gap: 8px; align-items: center;
    background: none; color: inherit; font: inherit; padding: 9px 6px;
    border: none; text-align: left;
  }
  .nav .x { opacity: 0; height: 30px; }
  .nav:hover .x, .nav:focus-within .x { opacity: 1; }
  .nav .x:hover { color: var(--danger); }
  .nav-name {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    overflow: hidden;
  }
  .nav-name :global(svg) { flex: none; color: var(--text-3, var(--muted)); opacity: 0.9; }
  .nav.active .nav-name :global(svg) { color: var(--accent-2, #a48bff); opacity: 1; }
  .nav-text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count {
    flex: none;
    font-size: 10.5px;
    color: var(--text-3, var(--muted));
    font-variant-numeric: tabular-nums;
    opacity: 0.75;
  }

  .content {
    flex: 1;
    overflow-y: auto;
    padding: 16px 24px 14px 20px;
    min-width: 0;
    scrollbar-gutter: stable;
  }
  .content-head {
    position: sticky; top: -16px; z-index: 2; background: var(--bg);
    display: flex; align-items: center; gap: 10px; flex-wrap: wrap;
    padding: 14px 0; margin: -16px 0 12px; border-bottom: 1px solid var(--line);
  }
  @supports (backdrop-filter: blur(1px)) {
    @media not (prefers-reduced-transparency: reduce) {
      .content-head {
        background: color-mix(in srgb, var(--bg) 84%, transparent);
        backdrop-filter: blur(18px) saturate(125%);
      }
    }
  }
  .heading { flex: 1 1 110px; min-width: 0; }
  .heading h2 {
    margin: 0; font-size: 20px; line-height: 1.3; letter-spacing: -.025em;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .heading span { font-size: 12px; color: var(--muted); }
  .finder {
    display: flex; align-items: center; gap: 8px; padding: 0 10px; height: 36px;
    width: clamp(200px, 24vw, 330px); background: var(--panel);
    border-radius: 9px; border: 1px solid var(--border); color: var(--muted);
  }
  .finder:focus-within { border-color: var(--accent-2); }
  .finder .search {
    flex: 1; min-width: 0; background: transparent; border: none;
    padding: 0; outline: none; font-size: 13px;
  }
  .search::placeholder { color: var(--muted); }
  kbd { font: 11px system-ui; border: 1px solid var(--border); padding: 1px 4px; border-radius: 4px; }
  .compact .grid { grid-template-columns: 1fr; gap: 1px; }
  .empty-state { text-align: center; }
  .empty-state strong { color: var(--text); font-size: 18px; }
  .empty-state button { display: inline-flex; align-items: center; gap: 7px; }
  .empty-state .chips { margin-top: 6px; justify-content: center; }
  h3 { font-size: 12px; text-transform: uppercase; letter-spacing: .06em; color: var(--muted); margin: 16px 0 8px; }

  .chips { display: flex; flex-wrap: wrap; gap: 8px; }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 11px;
    border-radius: 999px;
    background: var(--panel-2);
    border: 1px solid transparent;
    color: var(--text-2);
    font-size: 11.5px;
    cursor: pointer;
    transition: background 120ms ease, border-color 120ms ease, color 120ms ease;
  }
  .chip:hover { background: var(--panel-3); border-color: rgb(139 123 255 / 0.35); color: var(--text); }
  .chip :global(svg) { color: var(--text-3, var(--muted)); }
  .chip .count { color: var(--text-3, var(--muted)); font-variant-numeric: tabular-nums; }
  .grid {
    display: grid; gap: 4px;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
  }
  .pad { padding: 4px 14px; font-size: 12px; }
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 44px 0 36px;
    color: var(--muted);
  }
  .empty-state .art { width: 108px; height: 108px; opacity: 0.55; }
  .empty-state .art :global(svg) { width: 100%; height: 100%; display: block; }
  .empty-state p { margin: 0; font-size: 13px; letter-spacing: 0.01em; }

  .toast {
    position: fixed;
    z-index: 60;
    left: 50%;
    transform: translateX(-50%);
    bottom: 100px;
    max-width: 85vw;
    background: #101014f5;
    border: 1px solid #ffffff20;
    border-radius: 14px;
    padding: 10px 14px;
    box-shadow: 0 8px 30px #0007;
    color: var(--text);
    font-size: 12px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .toast-act {
    border: 0;
    border-radius: 5px;
    padding: 3px 9px;
    font-size: 11px;
    color: #fff;
    background: var(--accent);
    cursor: pointer;
  }
  .toast-act:hover { filter: brightness(1.1); }
  .muted { color: var(--muted); font-size: 12px; }
</style>
