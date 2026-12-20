#!/bin/sh
# Mounts the payload of every APEX in the Halium system image under /android/apex (/apex links
# there), so libhybris on the host finds Android's bionic and the other APEX libraries. Droidian's
# lxc-android mounter only handles flattened APEXes; Halium 14 images ship them as .apex files.
# Payloads are extracted once to a cache and extracted again only when the .apex is newer.
# PANTHEON_ANDROID_ROOT, PANTHEON_APEX_CACHE: alternative roots (tests);
# PANTHEON_DRY_MOUNT=1 prints the mount commands instead of running them.
set -eu

ANDROID="${PANTHEON_ANDROID_ROOT:-/android}"
CACHE="${PANTHEON_APEX_CACHE:-/var/lib/pantheon/apex}"
APEX_ROOT="$ANDROID/apex"

run() {
  if [ "${PANTHEON_DRY_MOUNT:-0}" = 1 ]; then echo "$*"; else "$@"; fi
}

[ -d "$ANDROID/system/apex" ] || {
  echo "apex-mount: no APEX folder in $ANDROID/system" >&2
  exit 1
}
mkdir -p "$CACHE" "$APEX_ROOT"
if ! mountpoint -q "$APEX_ROOT"; then
  run mount -t tmpfs -o mode=755 apex "$APEX_ROOT"
fi
# The container binds /apex and Android's init mounts its own tmpfs there; on a shared mount that
# tmpfs propagates back to the host and hides these payloads.
run mount --make-private "$APEX_ROOT"

for apex in "$ANDROID"/system/apex/* "$ANDROID"/system_ext/apex/*; do
  [ -e "$apex" ] || continue
  case "$apex" in
    *.capex)
      echo "apex-mount: skipping ${apex##*/}: compressed APEXes are not supported"
      continue
      ;;
    *.apex) ;;
    *) continue ;;
  esac
  name="${apex##*/}"
  name="${name%.apex}"
  img="$CACHE/$name.img"
  if [ ! -f "$img" ] || [ "$apex" -nt "$img" ]; then
    unzip -p "$apex" apex_payload.img >"$img.tmp"
    mv "$img.tmp" "$img"
  fi
  mkdir -p "$APEX_ROOT/$name"
  mountpoint -q "$APEX_ROOT/$name" 2>/dev/null || run mount -o ro,loop "$img" "$APEX_ROOT/$name"
done
