#!/usr/bin/env bats
# scripts/ci/package.sh builds the release tarball and its checksum file.

setup() {
  PKG="$BATS_TEST_DIRNAME/../../scripts/ci/package.sh"
  WORK="$(mktemp -d)"
  cd "$WORK" || exit 1
  mkdir -p isis devices/f13
  echo '#!/bin/sh' >isis/backup.sh
  echo 'codename = "f13"' >devices/f13/device.toml
  echo license >LICENSE
  echo readme >README.md
}

teardown() { rm -rf "$WORK"; }

@test "creates a versioned tarball and SHA256SUMS that verifies" {
  run "$PKG" 1.2.3 out
  [ "$status" -eq 0 ]
  [ -f out/isis-1.2.3.tar.gz ]
  (cd out && sha256sum -c SHA256SUMS)
}

@test "tarball unpacks into one versioned folder with the tools" {
  "$PKG" 1.2.3 out
  tar -tzf out/isis-1.2.3.tar.gz | grep -qx 'isis-1.2.3/isis/backup.sh'
  tar -tzf out/isis-1.2.3.tar.gz | grep -qx 'isis-1.2.3/devices/f13/device.toml'
  tar -tzf out/isis-1.2.3.tar.gz | grep -qx 'isis-1.2.3/LICENSE'
}

@test "fails when the isis folder is missing" {
  rm -rf isis
  run "$PKG" 1.2.3 out
  [ "$status" -ne 0 ]
}

@test "requires a version argument" {
  run "$PKG"
  [ "$status" -ne 0 ]
}
