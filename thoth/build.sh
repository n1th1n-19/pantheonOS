#!/usr/bin/env bash
# Thoth: cross-builds sherpa-onnx's speech programs for arm64 at the commit pinned in
# thoth/sherpa.lock and packages them as pantheon-thoth (/usr/lib/pantheon/thoth):
# sherpa-onnx-offline (speech to text), sherpa-onnx-offline-tts (text to speech) and
# sherpa-onnx-keyword-spotter (wake phrase). They are fully static: the root filesystem is armhf with
# no arm64 C library, and sherpa-onnx's "static" release still needs one (/lib/ld-linux-aarch64.so.1).
# Pinned to the last 1.x release: 2.0 dropped espeak-ng, and its lexicon replacement skips any word
# it does not know (names, model names), which an assistant cannot do.
# sherpa-onnx's CMake fetches its static ONNX Runtime and other dependencies, pinned by hash.
#
# Usage: build.sh [--out DIR] [--dry-run]
#   --out      where the .deb goes (default ~/.cache/pantheon/thoth)
#   --dry-run  print the container command and stop
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib/deb.sh
. "$here/../scripts/lib/deb.sh"
out="$HOME/.cache/pantheon/thoth" dry_run=0
IFS='|' read -r _ tag commit <"$here/sherpa.lock"
programs=(sherpa-onnx-offline sherpa-onnx-offline-tts sherpa-onnx-keyword-spotter)

package() {
  local bin="$1" data p deb="$out/pantheon-thoth_${tag#v}_arm64.deb"
  data="$(mktemp -d)"
  for p in "${programs[@]}"; do
    install -D -m 755 "$bin/$p" "$data/usr/lib/pantheon/thoth/$p"
  done
  install -D -m 755 "$bin/thoth" "$data/usr/bin/thoth"
  mkdeb "$data" pantheon-thoth "${tag#v}" arm64 "speech programs for PantheonOS (Thoth)" \
    "The thoth voice daemon, and speech to text, text to speech and keyword spotting from sherpa-onnx $tag, static for arm64." "$deb"
  rm -rf "$data"
  echo "thoth: $deb"
}

while [ $# -gt 0 ]; do
  case "$1" in
    --out)
      out="${2:?--out needs a folder}"
      shift
      ;;
    --dry-run) dry_run=1 ;;
    *)
      sed -n '11,13p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
      exit 2
      ;;
  esac
  shift
done

if [ -n "${PANTHEON_PACKAGE_ONLY:-}" ]; then
  package "$PANTHEON_PACKAGE_ONLY"
  exit 0
fi

inside="set -e
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends crossbuild-essential-arm64 make cmake git python3 ca-certificates >/dev/null
git init -q /src && cd /src
git fetch -q --depth 1 https://github.com/k2-fsa/sherpa-onnx $commit && git checkout -q FETCH_HEAD
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_SYSTEM_NAME=Linux -DCMAKE_SYSTEM_PROCESSOR=aarch64 \
  -DCMAKE_C_COMPILER=aarch64-linux-gnu-gcc -DCMAKE_CXX_COMPILER=aarch64-linux-gnu-g++ \
  -DBUILD_SHARED_LIBS=OFF -DSHERPA_ONNX_ENABLE_BINARY=ON -DSHERPA_ONNX_ENABLE_PORTAUDIO=OFF \
  -DSHERPA_ONNX_ENABLE_WEBSOCKET=OFF -DSHERPA_ONNX_ENABLE_PYTHON=OFF -DSHERPA_ONNX_ENABLE_TESTS=OFF \
  -DSHERPA_ONNX_BUILD_C_API_EXAMPLES=OFF -DCMAKE_EXE_LINKER_FLAGS=-static
cmake --build build -j6 --target ${programs[*]} sherpa-onnx-c-api
mkdir -p /out/bin
for p in ${programs[*]}; do aarch64-linux-gnu-strip -o /out/bin/\$p build/bin/\$p; done
# the static libraries crates/thoth links through sherpa-onnx-sys (SHERPA_ONNX_LIB_DIR)
rm -rf /out/lib && mkdir -p /out/lib && find build -name '*.a' -exec cp {} /out/lib/ \\;
rustup target add aarch64-unknown-linux-gnu
export SHERPA_ONNX_LIB_DIR=/out/lib CARGO_HOME=/out/cargo-home CARGO_TARGET_DIR=/out/cargo
# sherpa-onnx-sys links libstdc++ as a shared library, which would leave the program needing
# libstdc++.so.6; with the .so out of the way and the archives in one group, it is fully static
mv /usr/lib/gcc-cross/aarch64-linux-gnu/14/libstdc++.so /usr/lib/gcc-cross/aarch64-linux-gnu/14/libstdc++.so.off
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc RUSTFLAGS='-C target-feature=+crt-static -C link-arg=-Wl,--start-group -C link-arg=-l:libstdc++.a -C link-arg=-l:libgcc.a -C link-arg=-l:libgcc_eh.a -C link-arg=-l:libc.a -C link-arg=-Wl,--end-group'
cd /repo && cargo build --locked --release -p thoth --features engine --target aarch64-unknown-linux-gnu
aarch64-linux-gnu-strip -o /out/bin/thoth /out/cargo/aarch64-unknown-linux-gnu/release/thoth
if aarch64-linux-gnu-readelf -d /out/bin/thoth | grep NEEDED; then echo 'thoth is not static' >&2; exit 1; fi"
out="$(realpath -m "$out")"
# capped so the PC stays usable during the build
# Debian's own rustc (1.85) is older than the workspace needs; this image is trixie with rustup
run=(podman run --rm --cpus 6 --memory 6g -v "$out:/out:Z" -v "$here/..:/repo:ro,z"
  docker.io/library/rust:1.100.1-slim-trixie bash -c "$inside")
if [ "$dry_run" = 1 ]; then
  echo "${run[*]}"
  exit 0
fi
mkdir -p "$out"
"${run[@]}"
package "$out/bin"
