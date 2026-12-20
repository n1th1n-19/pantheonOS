#!/usr/bin/env bash
# Atlas: builds a phone's kernel from pinned sources inside a container, checks its config for Halium,
# and optionally packs a boot.img from the phone's stock one (from an Isis backup).
#
# Usage: build.sh --device CODENAME [--work DIR] [--stock-boot BOOT_IMG] [--jobs N] [--dry-run]
#   --work        sources and build output (default ~/.cache/pantheon/atlas)
#   --stock-boot  stock boot.img to pack the new kernel into (writes <work>/<codename>/boot.img)
#   --dry-run     print every step, change nothing
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# toml_get / toml_list
source "$repo/isis/lib.sh"
die() {
  echo "atlas: $*" >&2
  exit 1
}

usage() { sed -n '5,9p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; }

codename="" work="$HOME/.cache/pantheon/atlas" stock="" jobs="$(nproc)" dry_run=0
while [ $# -gt 0 ]; do
  case "$1" in
    --device)
      codename="${2:?--device needs a codename}"
      shift
      ;;
    --work)
      work="${2:?--work needs a folder}"
      shift
      ;;
    --stock-boot)
      stock="${2:?--stock-boot needs a file}"
      shift
      ;;
    --jobs)
      jobs="${2:?--jobs needs a number}"
      shift
      ;;
    --dry-run) dry_run=1 ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      usage >&2
      exit 2
      ;;
  esac
  shift
done
[ -n "$codename" ] || {
  usage >&2
  exit 2
}

dev="$repo/devices/$codename/kernel"
toml="$dev/kernel.toml"
[ -f "$toml" ] || die "no kernel file at devices/$codename/kernel/kernel.toml"

source_url="$(toml_get "$toml" source)"
commit="$(toml_get "$toml" commit)"
defconfig="$(toml_get "$toml" defconfig)"
arch="$(toml_get "$toml" arch)"
image="$(toml_get "$toml" image)"
mapfile -t make_env < <(toml_list "$toml" make_env)
mapfile -t common < <(toml_list "$toml" common_fragments)

engine="$(command -v podman || command -v docker || echo podman)"
tag="pantheon-kbuild:20.04"
src="$work/$codename/src"
out="$work/$codename/out"
tools="$work/tools"

run() {
  echo "+ $*"
  [ "$dry_run" -eq 1 ] || "$@"
}

# Runs a command in the build container with the work dir at /w and this repo at /repo (read-only).
in_container() {
  local env_args=() e
  for e in "ARCH=$arch" "${make_env[@]}"; do env_args+=(-e "$e"); done
  run "$engine" run --rm -v "$work:/w:Z" -v "$repo:/repo:ro,Z" -w "/w/$codename/src" "${env_args[@]}" "$tag" "$@"
}

fragments=()
for f in "${common[@]}"; do fragments+=("/w/tools/common_fragments/$f"); done
fragments+=("/repo/devices/$codename/kernel/pantheon.config")

echo "atlas: kernel $source_url at $commit"
[ "$dry_run" -eq 1 ] || mkdir -p "$src" "$out" "$tools"
if [ "$dry_run" -eq 1 ] || [ "$(git -C "$src" rev-parse HEAD 2>/dev/null)" != "$commit" ]; then
  run git -C "$src" init -q
  run git -C "$src" fetch -q --depth 1 "$source_url" "$commit"
  run git -C "$src" checkout -q --detach FETCH_HEAD
fi
run "$repo/atlas/apply-patches.sh" "$src" "$dev/patches"
echo "atlas: tools from sources.lock: $(grep -E '^(common_fragments|mer-kernel-check)\|' "$repo/atlas/sources.lock" | cut -d'|' -f1,3 | paste -sd' ')"
run "$repo/atlas/fetch.sh" "$tools" common_fragments mer-kernel-check
run "$engine" build -q -t "$tag" -f "$repo/atlas/Containerfile" "$repo/atlas"

in_container make -s O="/w/$codename/out" "$defconfig"
in_container scripts/kconfig/merge_config.sh -m -O "/w/$codename/out" "/w/$codename/out/.config" "${fragments[@]}"
in_container make -s O="/w/$codename/out" olddefconfig
in_container perl /w/tools/mer-kernel-check/mer_verify_kernel_config "/w/$codename/out/.config"
in_container nice -n 19 make O="/w/$codename/out" -j"$jobs"

[ "$dry_run" -eq 1 ] || [ -f "$out/$image" ] || die "build finished without $image"
echo "atlas: kernel at $out/$image"

if [ -n "$stock" ]; then
  run env ATLAS_TOOLS="$tools" "$repo/atlas/pack-boot.sh" "$stock" "$out/$image" "$work/$codename/boot.img"
fi
