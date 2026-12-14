#!/usr/bin/env bash
# Private PipeWire socket, virtual loopback and policy manager without hardware monitors.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} != --private ]]; then
    cargo test -p audio-core --test pipewire_loopback --no-run
    exec dbus-run-session -- bash scripts/test-pipewire.sh --private
fi
tmp=$(mktemp -d)
cleanup() {
    if [[ -n ${wp:-} ]]; then kill "$wp" 2>/dev/null || true; fi
    if [[ -n ${pw:-} ]]; then kill "$pw" 2>/dev/null || true; fi
    wait || true
    rm -rf "$tmp"
}
trap cleanup EXIT
export GIO_USE_VFS=local
export XDG_RUNTIME_DIR="$tmp" PIPEWIRE_RUNTIME_DIR="$tmp" PIPEWIRE_REMOTE=wag-test
export XDG_CONFIG_HOME="$tmp" XDG_STATE_HOME="$tmp" XDG_CACHE_HOME="$tmp"
mkdir -p "$tmp/pipewire/pipewire.conf.d" "$tmp/wireplumber/wireplumber.conf.d"
printf '%s\n' 'context.properties = { core.name = wag-test }' \
    'context.modules = [ { name = libpipewire-module-loopback args = {
        audio.position = [ FL FR ]
        capture.props = { node.name = wag-soak-sink media.class = Audio/Sink }
        playback.props = { node.name = wag-soak-source media.class = Audio/Source }
    } } ]' > "$tmp/pipewire/pipewire.conf.d/test.conf"
printf '%s\n' 'wireplumber.profiles = { wag-test = {
    inherits = [ base ] metadata.sm-settings = required
    metadata.sm-objects = required policy.standard = required
} }' > "$tmp/wireplumber/wireplumber.conf.d/test.conf"
pipewire & pw=$!
for _ in {1..100}; do [[ -S $tmp/wag-test ]] && break; sleep .05; done
[[ -S $tmp/wag-test ]]
wireplumber -p wag-test & wp=$!
sleep 1
kill -0 "$pw" "$wp"
timeout 90 cargo test -p audio-core --test pipewire_loopback -- --ignored --nocapture
