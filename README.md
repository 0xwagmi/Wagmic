<p align="center">
  <img src="static/icon.png" width="140" height="140" alt="Wagmic" />
</p>

<h1 align="center">Wagmic</h1>

<p align="center"><strong>Wagmify is now Wagmic.</strong> Your mic. Your sound.</p>

<p align="center">
  <a href="https://wagmic.com">Website</a> ·
  <a href="https://github.com/0xwagmi/Wagmic/releases">Downloads</a> ·
  <a href="https://github.com/0xwagmi/Wagmic/issues">Report an issue</a>
</p>

<p align="center"><em>Soundboard and music player that Discord hears as your microphone.</em></p>

<p align="center">
  <img alt="status" src="https://img.shields.io/badge/status-early%20alpha-orange" />
  <img alt="audio" src="https://img.shields.io/badge/audio-Linux%20(PipeWire)-informational" />
  <img alt="source license" src="https://img.shields.io/badge/source-MIT-blue" />
</p>

Wagmic plays audio into a virtual microphone, so everyone in the call hears it as
your voice. Your own mic still works at the same time: talk and fire a sound effect
over yourself, and nobody needs to know which came from where.

It started as a soundboard. It is now two things in one window:

**Soundboard.** Your folders of clips, a 16-pad grid with global hotkeys, and a
timeline for arranging a few of them. Click to send to the call, hold the headphone
button to hear it yourself first.

**Player.** Search a track and play it into the call, the way Spotify does it in your
presence. Tracks stream, get cached as they play, and save into your music library
when you want to keep one. If you have a Last.fm key, your loved tracks and tag
stations show up too. Music is in the Online tab, next to the soundboard.

Some smaller things: a bar at the bottom keeps the current track reachable from any
tab. Optional Discord presence shows what you are playing, sent to Discord on your
machine and nowhere else. On launch it checks the releases page and tells you when
a new version is out, once.

> **Early alpha.** The Linux / PipeWire path is what I run and test. Windows and
> macOS build and have a `cpal` backend, but their audio has not been tested on real
> hardware yet, so treat them as unfinished.

## Source and official downloads

Building this repository gives you **Wagmic Free**. The public source and
GitHub-generated source archives are MIT-licensed. They do not contain Pro code.

[Official releases](https://github.com/0xwagmi/Wagmic/releases) also host
installers. Releases labelled **Unified** combine Free and optional proprietary
Pro features in one app. Free requires no account or purchase. The MIT license
does not cover the proprietary additions. If you want only the open-source
edition, build from source instead of installing a Unified release.

## Platforms

| Platform | Runs | Audio | Virtual mic |
|---|:--:|---|---|
| Linux (PipeWire) | yes | native `pipewire-rs` | created for you (`pw-loopback`) |
| Windows | yes | `cpal` (WASAPI) | you install VB-CABLE |
| macOS | yes | `cpal` (CoreAudio) | you install BlackHole |

Every OS needs a virtual cable for this to work, and only Linux lets a program
create one. On Windows and macOS you install the free driver once, Wagmic finds it
and routes to it. The Discord side is one setting: pick the virtual device as your
input, and turn off Noise Suppression, Echo Cancellation and Automatic Gain, which
would otherwise chew up the audio. Per-platform details are in
[`docs/PLATFORM-AUDIO.md`](docs/PLATFORM-AUDIO.md).

## Install

Releases through v0.3.0 use the Wagmify name. The desktop command remains `wagmify`.

Linux, no root, from the latest release:

```bash
curl -fsSL https://raw.githubusercontent.com/0xwagmi/Wagmic/main/scripts/install-release.sh | bash
```

It downloads the `.deb` from the newest release, checks it against `SHA256SUMS`, and
puts the binary, icons and menu entry in `~/.local`. `--version v0.2.0` pins a
release; `--appimage` uses the AppImage instead, which is what you want off Debian.

Windows: download the `x64-setup.exe` installer (for example, `Wagmify_0.3.0_x64-setup.exe`).

macOS (experimental): open the universal DMG and drag Wagmic to Applications.
Install [BlackHole 2ch](https://existential.audio/blackhole/) and select it
as Wagmic's output and Discord's input. Allow microphone access to mix in
your voice. This build is ad-hoc signed, not notarized by Apple, and may
be blocked by Gatekeeper.

From source, on any of the three:

```bash
npm install
npm run tauri dev        # development window, rebuilds on save
./scripts/install.sh     # packaged build into ~/.local, adds the wagmify command
```

`./scripts/uninstall.sh` removes it again, `--purge` takes the settings and
downloaded tools with it.

Closing the window leaves Wagmic in the tray, since a soundboard is most useful
while its window is shut. On GNOME the tray needs the AppIndicator extension, which
Ubuntu ships enabled.

## Requirements

- Linux: PipeWire 1.0 or newer. Everything else is bundled.
- Music search needs `yt-dlp`, which the import panel downloads into the app's data
  folder on first use. Nothing else is installed system-wide.
- Last.fm is optional. Create an application at `last.fm/api`, paste the API key in
  Settings, and tag stations and loved tracks appear. No key, no Last.fm, everything
  else still works.

## Pads and hotkeys

Click an empty pad to search the library. Pick a sound or drag it from the
results onto a pad. Drag between pads to swap assignments, including shortcuts.
Right-click a filled pad (or use Edit pads) to rename it, change its accent,
replace the file or set a global shortcut. Clearing a pad releases its shortcut.

Use Ctrl, Alt or Super with a key, or an F-key alone. Existing unsafe shortcuts
are shown but not activated. If a sound is unavailable, replace it to keep the
shortcut. Desktop shortcuts use the slot number (1–16), even after a swap.

On Linux global hotkeys are X11 grabs, so under a Wayland session they only fire
while an X11 window has focus. The way around that is a desktop shortcut at the
compositor level: point it at

```bash
wagmify --pad 3
```

which asks the running instance to play pad 3, and works on Wayland, X11, and while
a game has focus. The same flag works as a cold start.

## How it is built

Rust for the audio, Tauri 2 for the window, Svelte for the interface. Decoding is
`symphonia`, pure Rust, so there is no ffmpeg to install. On Linux the engine talks
PipeWire directly through `pipewire-rs`. The result is one binary with the UI baked
in, no runtime to install.

```
crates/audio-core/     the audio engine: decode, mix, stream, cache, denoise
src-tauri/             the app: commands, library, Online, Discord, updates
src/                   Svelte frontend
docs/                  architecture, decisions, platform notes, roadmap
```

The engine keeps one persistent virtual mic, mixes every voice into it and applies
its own limiter, so five sounds at once do not clip. Streamed music and local files
go through the same mixer. There is an optional RNNoise gate on the mic path for
people whose real mic hisses between words.

## Tests and releases

```bash
cargo test --workspace     # engine, cache, matching, presence, updates
npm run check              # svelte-check
```

Public CI checks the open-source edition only. Unified installers are built
separately and reviewed before publication. The public tag identifies the Free
source, not all the code in the Unified installer. Verify downloads against
`SHA256SUMS` on the release page.

## License

Public source: MIT, see [LICENSE](LICENSE). The interface and icon art are part of the repository.
