#!/usr/bin/env bash
# Athena: cross-builds llama.cpp's llama-server and llama-bench for arm64 at the commit pinned in
# athena/llama.lock and packages them as pantheon-athena (/usr/lib/pantheon/athena). The binaries
# are statically linked: the root filesystem is armhf and has no arm64 C library. The F13's
# Cortex-A55 cores have fp16 but no dot-product instructions, so the build targets armv8.2-a+fp16.
# OpenMP is off: libgomp cannot be linked statically here, and ggml has its own thread pool.
# Feed the .deb to osiris/rootfs.sh --debs, or install it on the phone with dpkg -i.
#
# Usage: build.sh [--out DIR] [--dry-run]
#   --out      where the .deb goes (default ~/.cache/pantheon/athena)
#   --dry-run  print the container command and stop
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
out="$HOME/.cache/pantheon/athena" dry_run=0
IFS='|' read -r _ tag commit <"$here/llama.lock"

# PANTHEON_PACKAGE_ONLY or the build leaves llama-server and llama-bench in BIN
package() {
  local bin="$1" stage deb
  stage="$(mktemp -d)"
  install -D -m 755 "$bin/llama-server" "$stage/data/usr/lib/pantheon/athena/llama-server"
  install -D -m 755 "$bin/llama-bench" "$stage/data/usr/lib/pantheon/athena/llama-bench"
  mkdir -p "$stage/control"
  cat >"$stage/control/control" <<EOF
Package: pantheon-athena
Version: ${tag#b}
Architecture: arm64
Maintainer: PantheonOS <https://github.com/n1th1n-19/pantheonOS>
Description: llama.cpp server for PantheonOS (Athena)
 llama-server and llama-bench from llama.cpp $tag, statically linked for arm64.
EOF
  echo 2.0 >"$stage/debian-binary"
  tar -C "$stage/control" -czf "$stage/control.tar.gz" --owner=0 --group=0 .
  tar -C "$stage/data" -czf "$stage/data.tar.gz" --owner=0 --group=0 .
  deb="$out/pantheon-athena_${tag#b}_arm64.deb"
  rm -f "$deb"
  (cd "$stage" && ar rc "$deb" debian-binary control.tar.gz data.tar.gz)
  rm -rf "$stage"
  echo "athena: $deb"
}

while [ $# -gt 0 ]; do
  case "$1" in
    --out)
      out="${2:?--out needs a folder}"
      shift
      ;;
    --dry-run) dry_run=1 ;;
    *)
      sed -n '8,10p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
      exit 2
      ;;
  esac
  shift
done

if [ -n "${PANTHEON_PACKAGE_ONLY:-}" ]; then
  mkdir -p "$out"
  package "$PANTHEON_PACKAGE_ONLY"
  exit 0
fi

inside="set -e
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends crossbuild-essential-arm64 make cmake git ca-certificates >/dev/null
git init -q /src && cd /src
git fetch -q --depth 1 https://github.com/ggml-org/llama.cpp $commit && git checkout -q FETCH_HEAD
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_SYSTEM_NAME=Linux -DCMAKE_SYSTEM_PROCESSOR=aarch64 \
  -DCMAKE_C_COMPILER=aarch64-linux-gnu-gcc -DCMAKE_CXX_COMPILER=aarch64-linux-gnu-g++ \
  -DGGML_NATIVE=OFF -DGGML_CPU_ARM_ARCH=armv8.2-a+fp16 -DGGML_OPENMP=OFF -DBUILD_SHARED_LIBS=OFF \
  -DLLAMA_CURL=OFF -DLLAMA_OPENSSL=OFF -DLLAMA_BUILD_TESTS=OFF -DCMAKE_EXE_LINKER_FLAGS=-static
cmake --build build -j6 --target llama-server llama-bench
mkdir -p /out/bin
aarch64-linux-gnu-strip -o /out/bin/llama-server build/bin/llama-server
aarch64-linux-gnu-strip -o /out/bin/llama-bench build/bin/llama-bench"
out="$(realpath -m "$out")"
# capped so the PC stays usable during the build
run=(podman run --rm --cpus 6 --memory 8g -v "$out:/out:Z" docker.io/library/debian:trixie bash -c "$inside")
if [ "$dry_run" = 1 ]; then
  echo "${run[*]}"
  exit 0
fi
mkdir -p "$out"
"${run[@]}"
package "$out/bin"
