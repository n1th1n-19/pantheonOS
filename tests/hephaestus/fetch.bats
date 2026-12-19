#!/usr/bin/env bats
# hephaestus/fetch.sh downloads a pinned Halium image, checks its hash and extracts the rootfs image.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  # A stand-in archive with the same layout as the UBports artifact.
  mkdir -p "$TMP/src/system/var/lib/lxc/android"
  echo "rootfs" >"$TMP/src/system/var/lib/lxc/android/android-rootfs.img"
  tar -cJf "$TMP/halium.tar.xz" -C "$TMP/src" system
  sha=$(sha256sum "$TMP/halium.tar.xz" | cut -d' ' -f1)
  bytes=$(stat -c %s "$TMP/halium.tar.xz")
  printf 'test-image|file://%s|%s|%s\n' "$TMP/halium.tar.xz" "$sha" "$bytes" >"$TMP/halium.lock"
}

teardown() { rm -rf "$TMP"; }

@test "downloads, verifies and extracts android-rootfs.img" {
  run env HEPHAESTUS_LOCK="$TMP/halium.lock" "$REPO/hephaestus/fetch.sh" test-image "$TMP/out"
  [ "$status" -eq 0 ]
  [ "$(cat "$TMP/out/test-image/android-rootfs.img")" = rootfs ]
}

@test "refuses an archive whose hash does not match" {
  sed -i 's/|[0-9a-f]\{64\}|/|0000000000000000000000000000000000000000000000000000000000000000|/' "$TMP/halium.lock"
  run env HEPHAESTUS_LOCK="$TMP/halium.lock" "$REPO/hephaestus/fetch.sh" test-image "$TMP/out"
  [ "$status" -eq 1 ]
  [ ! -e "$TMP/out/test-image/android-rootfs.img" ]
}

@test "refuses an unknown image name" {
  run env HEPHAESTUS_LOCK="$TMP/halium.lock" "$REPO/hephaestus/fetch.sh" nope "$TMP/out"
  [ "$status" -eq 1 ]
}

@test "the shipped lock pins Halium 14 by CI build number and hash" {
  grep -qE '^halium-14-arm64\|https://ci\.ubports\.com/.*/halium-14\.0/[0-9]+/artifact/[^|]+\|[0-9a-f]{64}\|[0-9]+$' "$REPO/hephaestus/halium.lock"
}
