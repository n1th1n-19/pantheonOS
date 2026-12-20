#!/usr/bin/env bash
# Hephaestus: builds Droidian's libhybris for armhf without the 64-bit off_t/time_t ABI that Debian
# trixie turns on by default. Built with it, bionic gets glibc's 64-bit mmap and clock functions and
# host-side Android properties stay empty (droidian/libhybris#4). Builds in an armhf Debian container,
# so the PC needs ARM emulation (qemu-user-static). Feed the result to osiris/rootfs.sh --debs.
#
# Usage: libhybris.sh [--out DIR] [--dry-run]
#   --out  where the .deb files go (default ~/.cache/pantheon/hephaestus/libhybris)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
out="$HOME/.cache/pantheon/hephaestus/libhybris" dry_run=0
while [ $# -gt 0 ]; do
  case "$1" in
    --out)
      out="${2:?--out needs a folder}"
      shift
      ;;
    --dry-run) dry_run=1 ;;
    *)
      sed -n '7,8p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
      exit 2
      ;;
  esac
  shift
done

[ -e "${PANTHEON_BINFMT:-/proc/sys/fs/binfmt_misc}/qemu-arm" ] || {
  echo "hephaestus: no ARM emulation on this PC; install qemu-user-static (Fedora: qemu-user-static-arm)" >&2
  exit 1
}

IFS='|' read -r _ src commit <<<"$(grep '^libhybris-source|' "$here/libhybris.lock")"
IFS='|' read -r _ image _ <<<"$(grep '^build-image|' "$here/libhybris.lock")"
IFS='|' read -r _ key_url key_sha <<<"$(grep '^droidian-bootstrap-key|' "$here/../osiris/sources.lock")"

run() {
  echo "+ $*"
  [ "$dry_run" -eq 1 ] || "$@"
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
if [ "$dry_run" -eq 0 ]; then
  mkdir -p "$out"
  curl -sSfL -o "$work/droidian.gpg" "$key_url"
  echo "$key_sha  $work/droidian.gpg" | sha256sum -c --quiet - || {
    echo "hephaestus: the Droidian archive key does not match its pinned hash" >&2
    exit 1
  }
fi
run podman run --rm --platform linux/arm/v7 --security-opt label=disable \
  -v "$here/libhybris-build.sh:/build.sh:ro" -v "$work/droidian.gpg:/droidian.gpg:ro" -v "$out:/out" \
  "$image" bash /build.sh "$src" "$commit"
[ "$dry_run" -eq 1 ] || echo "hephaestus: libhybris packages in $out"
