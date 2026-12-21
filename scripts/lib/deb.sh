#!/usr/bin/env bash
# Shared by PantheonOS's package scripts (athena, hephaestus, osiris): builds a .deb with ar and
# tar, so the build host needs no dpkg.
#
# mkdeb DATA NAME VERSION ARCH SUMMARY DETAIL OUT
#   DATA     folder laid out as the package's files (DATA/usr/bin/...)
#   SUMMARY  one-line description; DETAIL  the second description line
#   OUT      the .deb to write

mkdeb() {
  local data="$1" name="$2" version="$3" arch="$4" summary="$5" detail="$6" deb="$7" stage
  stage="$(mktemp -d)"
  mkdir -p "$stage/control"
  cat >"$stage/control/control" <<CONTROL
Package: $name
Version: $version
Architecture: $arch
Maintainer: PantheonOS <https://github.com/n1th1n-19/pantheonOS>
Description: $summary
 $detail
CONTROL
  echo 2.0 >"$stage/debian-binary"
  tar -C "$stage/control" -czf "$stage/control.tar.gz" --owner=0 --group=0 .
  chmod 755 "$data" # mktemp makes it 0700, which would land on /
  tar -C "$data" -czf "$stage/data.tar.gz" --owner=0 --group=0 .
  mkdir -p "$(dirname "$deb")"
  rm -f "$deb"
  deb="$(realpath "$deb")"
  (cd "$stage" && ar rc "$deb" debian-binary control.tar.gz data.tar.gz)
  rm -rf "$stage"
}
