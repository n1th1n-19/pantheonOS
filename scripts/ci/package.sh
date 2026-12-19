#!/usr/bin/env bash
# Builds isis-<version>.tar.gz (backup tools, device files, license) plus SHA256SUMS in OUT_DIR.
# Usage: package.sh <version> <out-dir>
set -euo pipefail

version="${1:?usage: package.sh <version> <out-dir>}"
out="${2:?usage: package.sh <version> <out-dir>}"
name="isis-$version"

for path in isis devices LICENSE README.md; do
  [ -e "$path" ] || {
    echo "package: $path is missing" >&2
    exit 1
  }
done

mkdir -p "$out"
tar --sort=name --owner=0 --group=0 --numeric-owner \
  --transform "s,^,$name/," \
  -czf "$out/$name.tar.gz" isis devices LICENSE README.md
(cd "$out" && sha256sum "$name.tar.gz" >SHA256SUMS)
echo "package: $out/$name.tar.gz"
