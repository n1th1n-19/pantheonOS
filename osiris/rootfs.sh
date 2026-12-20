#!/usr/bin/env bash
# Osiris: builds PantheonOS's root filesystem (rootfs.img) with debos inside its official container,
# which runs the build in a small KVM machine (no root or ARM emulation needed on the host).
#
# Usage: rootfs.sh --ssh-key PUBLIC_KEY [--device CODENAME] [--debs DIR] [--out DIR] [--dry-run]
#   --ssh-key  the owner's SSH public key, the only way to log in at first
#   --device   add devices/CODENAME/rootfs (overlay/ and setup.sh) for that phone
#   --debs     local .deb builds that replace installed packages (hephaestus/libhybris.sh output)
#   --out      where rootfs.img goes (default ~/.cache/pantheon/osiris)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
key="" device="" debs="" out="$HOME/.cache/pantheon/osiris" dry_run=0
while [ $# -gt 0 ]; do
  case "$1" in
    --ssh-key)
      key="${2:?--ssh-key needs a file}"
      shift
      ;;
    --device)
      device="${2:?--device needs a codename}"
      shift
      ;;
    --debs)
      debs="${2:?--debs needs a folder}"
      shift
      ;;
    --out)
      out="${2:?--out needs a folder}"
      shift
      ;;
    --dry-run) dry_run=1 ;;
    *)
      sed -n '5,9p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
      exit 2
      ;;
  esac
  shift
done
[ -n "$key" ] || {
  echo "osiris: --ssh-key is required" >&2
  exit 2
}
[ -f "$key" ] || {
  echo "osiris: $key not found" >&2
  exit 1
}
grep -qE '^(ssh-(ed25519|rsa)|ecdsa-sha2-nistp(256|384|521)|sk-ssh-ed25519@openssh.com) ' "$key" || {
  echo "osiris: $key is not an SSH public key (use the .pub file, never the private key)" >&2
  exit 1
}

device_dir=""
if [ -n "$device" ]; then
  device_dir="$(cd "$here/.." && pwd)/devices/$device/rootfs"
  [ -d "$device_dir" ] || {
    echo "osiris: no rootfs files for $device (expected $device_dir)" >&2
    exit 1
  }
fi

if [ -n "$debs" ]; then
  compgen -G "$debs/*.deb" >/dev/null || {
    echo "osiris: no .deb files in $debs" >&2
    exit 1
  }
fi

lock="$here/sources.lock"
IFS='|' read -r _ key_url key_sha <<<"$(grep '^droidian-bootstrap-key|' "$lock")"
IFS='|' read -r _ image _ <<<"$(grep '^debos-image|' "$lock")"

run() {
  echo "+ $*"
  [ "$dry_run" -eq 1 ] || "$@"
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
recipe="$work/recipe"

echo "osiris: recipe $here/rootfs/pantheon.yaml, debos $image"
[ -z "$device_dir" ] || echo "osiris: phone files $device_dir"
[ -z "$debs" ] || echo "osiris: local packages $debs"
if [ "$dry_run" -eq 0 ]; then
  cp -R "$here/rootfs" "$recipe"
  mkdir -p "$recipe/key" "$out"
  cp "$key" "$recipe/key/authorized_keys"
  # debos needs both paths even without --device: an empty overlay and a setup step that does nothing
  mkdir -p "$recipe/device/overlay"
  printf '#!/bin/sh\n' >"$recipe/device/setup.sh"
  # debos needs the folder even without --debs; local-debs.sh does nothing when it is empty
  mkdir -p "$recipe/debs/var/cache/pantheon/debs"
  [ -z "$debs" ] || cp "$debs"/*.deb "$recipe/debs/var/cache/pantheon/debs/"
  if [ -n "$device_dir" ]; then
    [ ! -d "$device_dir/overlay" ] || cp -R "$device_dir/overlay/." "$recipe/device/overlay/"
    [ ! -f "$device_dir/setup.sh" ] || cp "$device_dir/setup.sh" "$recipe/device/setup.sh"
  fi
  # debos runs only executable scripts; cp onto the placeholder keeps the placeholder's 644
  chmod 755 "$recipe/device/setup.sh"
  curl -sSfL -o "$recipe/droidian-bootstrap.gpg" "$key_url"
  echo "$key_sha  $recipe/droidian-bootstrap.gpg" | sha256sum -c --quiet - || {
    echo "osiris: the Droidian bootstrap key does not match its pinned hash" >&2
    exit 1
  }
fi
run podman run --rm --device /dev/kvm --security-opt label=disable \
  -v "$recipe:/recipes" -v "$out:/out" -w /recipes "$image" \
  --artifactdir=/out --memory=4G --scratchsize=12G pantheon.yaml
[ "$dry_run" -eq 1 ] || echo "osiris: $out/rootfs.img"
