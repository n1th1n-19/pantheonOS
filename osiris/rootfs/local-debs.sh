#!/bin/sh
# Runs in the image chroot: replaces installed packages with the local builds in DIR (rootfs.sh
# --debs, e.g. libhybris from hephaestus/libhybris.sh) and holds them so apt keeps them. Local
# packages that are not installed (tests, extras) stay out, except PantheonOS's own (pantheon-*),
# which no archive provides. Does nothing for an empty DIR.
# Usage: local-debs.sh DIR
set -eu

debs="" names="" native="$(dpkg --print-architecture)" added=""
for deb in "${1:?folder}"/*.deb; do
  [ -e "$deb" ] || continue
  name="$(dpkg-deb -f "$deb" Package)"
  case "$name" in
    pantheon-*) ;;
    *) dpkg-query -W -f='${Status}' "$name" 2>/dev/null | grep -q 'ok installed' || continue ;;
  esac
  debs="$debs $deb" names="$names $name"
  # a package for another architecture (pantheon-athena is arm64) needs it added first
  arch="$(dpkg-deb -f "$deb" Architecture)"
  case " all $native $added " in
    *" $arch "*) ;;
    *)
      dpkg --add-architecture "$arch"
      added="$added $arch"
      ;;
  esac
done
[ -n "$debs" ] || exit 0
# shellcheck disable=SC2086 # word splitting is the point: one argument per package
apt-get install -y --allow-downgrades $debs
# shellcheck disable=SC2086
apt-mark hold $names
