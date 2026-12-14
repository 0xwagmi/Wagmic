# Audio endurance and hardware validation

Run from the repository root. The automated tests use synthetic signals only.
They don't open a microphone, use the system default output or join a call.

## Automated gate

```sh
cargo test -p audio-core --lib
cargo test -p audio-core --test audio_soak -- --ignored --nocapture
# Dedicated machine, optimized build, four hours:
WAGMIFY_SOAK_SECS=14400 cargo test --release -p audio-core --test audio_soak -- --ignored --nocapture
# Linux: requires PipeWire, WirePlumber 0.5+, dbus-run-session and timeout
scripts/test-pipewire.sh
```

The default soak runs for two minutes, finishing the last five-second cycle.
Each cycle attaches a microphone and monitor, enables sidetone, alternates
denoising, floods 96 requests into 64 voice slots, then stops and runs four
looped streams with immediate pause/seek/resume and a looping timeline.
The test also exercises ducking and recording where available. Pro decodes
each finalized recording and deletes it. Fixtures are in a temporary directory.

- Check the summaries in call, monitor order. At 48 kHz and 512 frames/block,
  expect about 93.75 call blocks/s and 81 monitor blocks/s including planned
  downtime. A pass catches major throughput loss, invalid samples, missing
  signal and cleanup failures; it does **not** certify latency or sound quality.
- Compare worst Stop All time and longest gap against the 10.67 ms block
  period. Investigate gaps over two periods in an idle release run, then
  repeat under realistic load. Note concurrent builds, sleep and CPU pressure.
- On Linux the per-cycle tuple is threads, open file descriptors and resident
  KiB. Inspect trends after warmup, not just initial vs final RSS: allocators
  retain memory. Counters read from /proc are zero when unavailable. On
  Windows/macOS log process handles/threads and private memory separately.
- PipeWire runs on a private socket and D-Bus session, with a virtual loopback and
  hardware discovery disabled. It checks three attach/play/capture/stop cycles,
  signal level and rough frequency, then rejects missing targets. This is not
  a physical speaker, Bluetooth or USB test.

## Attended release gate

Use headphones at low volume and a private test call with a consenting peer.
Record only with everyone's agreement. Save existing routing first. Log build
SHA, OS, backend, device models, sample rates, mode/profile, duration, symptoms,
timestamps and recovery time. Do not attach private audio to bug reports.

| Run | Procedure | Acceptance |
| --- | --- | --- |
| Wired | Speak with mic, monitor, then Hear myself. Toggle off while sound effects continue. | Peer hears one voice; self-monitoring only when enabled. No feedback or clipping. |
| USB | During music and a looping timeline unplug/replug mic, then output, separately. Try Keep off and manual reconnect. | Unaffected route continues. Offline state is accurate; no fallback to a different device. Keep off survives retries. |
| Bluetooth | Disconnect/reconnect headset, switch stereo to headset mode and back. | No stuck output, wrong pitch or surprise mic activation. Document OS profile limitations. |
| Format changes | Test mono input, 44.1/48 kHz and a different monitor rate. | Correct duration, pitch and channel placement; unsupported combinations fail visibly. |
| Discord | Peer listens to speech, music, overlapping sounds, rapid seek and Stop All during a timeline gap. | Check for dropouts, doubled voice, late sounds and drift. Test ducking on supported builds. |
| Pro only | Check local recording and, on Linux, remote capture. Disconnect remote source mid-take; stop and replay. | Correct participants for selected mode, warning on loss, local audio preserved, file decodes to expected duration. |
| Sleep and endurance | Suspend/resume during playback, then run a four-hour mixed session. Recheck device routing and Stop All. | No runaway resources, stale devices, hangs, repeated gaps or growing latency. |

Restore original routes, turn off sidetone and remove test recordings.
Mark unavailable cases **not tested**, not passed. Run this matrix separately
on Linux/PipeWire, Windows and macOS before declaring hardware readiness.
