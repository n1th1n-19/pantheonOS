#!/usr/bin/env bash
# Osiris: cross-builds PantheonOS's own programs (horus, mimir, hermes, metis, apis, eos, ra, thor, gaia) as static armhf binaries
# and packages them as pantheon-tools (/usr/bin). Feed the .deb to osiris/rootfs.sh --debs.
#
# Usage: tools.sh [--out DIR] [--dry-run]
#   --out      where the .deb goes (default ~/.cache/pantheon/osiris/tools)
#   --dry-run  print the build command and stop
# Needs the Rust target: rustup target add armv7-unknown-linux-musleabihf
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=scripts/lib/deb.sh
. "$repo/scripts/lib/deb.sh"
out="$HOME/.cache/pantheon/osiris/tools" dry_run=0
version="${PANTHEON_TOOLS_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/crates/hermes/Cargo.toml")}"
target=armv7-unknown-linux-musleabihf
tools=(horus mimir hermes metis apis eos ra thor gaia)
# Static musl has dlopen in libc.a, but Slint's font crate still asks the linker for -ldl.
stub="$repo/target/musl-stub"

while [ $# -gt 0 ]; do
  case "$1" in
    --out)
      out="${2:?--out needs a folder}"
      shift
      ;;
    --dry-run) dry_run=1 ;;
    *)
      sed -n '5,7p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
      exit 2
      ;;
  esac
  shift
done

package() {
  local bin="$1" data t
  data="$(mktemp -d)"
  for t in "${tools[@]}"; do
    install -D -m 755 "$bin/$t" "$data/usr/bin/$t"
  done
  mkdeb "$data" pantheon-tools "$version" armhf "PantheonOS programs: horus, mimir, hermes, metis, apis, eos, ra, thor, gaia" \
    "Camera (Horus), model manager (Mimir), API gateway (Hermes), tuning (Metis), system API (Apis), boot splash (Eos), interface (Ra), touch boost (Thor) and first-run setup (Gaia), statically linked." \
    "$out/pantheon-tools_${version}_armhf.deb"
  rm -rf "$data"
  echo "osiris: $out/pantheon-tools_${version}_armhf.deb"
}

if [ -n "${PANTHEON_PACKAGE_ONLY:-}" ]; then
  package "$PANTHEON_PACKAGE_ONLY"
  exit 0
fi

build=(env CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld
  "CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_RUSTFLAGS=-L $stub"
  cargo build --release --locked --target "$target")
for t in "${tools[@]}"; do build+=(-p "$t"); done
if [ "$dry_run" = 1 ]; then
  echo "${build[*]}"
  exit 0
fi
mkdir -p "$stub"
[ -e "$stub/libdl.a" ] || ar rc "$stub/libdl.a"
(cd "$repo" && "${build[@]}")
package "$repo/target/$target/release"
