#!/usr/bin/env bats
# hephaestus/libhybris.sh builds Droidian's libhybris for armhf without the 64-bit off_t/time_t ABI
# (droidian/libhybris#4) in an armhf Debian container. Dry runs check the inputs and the command.

bats_require_minimum_version 1.5.0

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  mkdir -p "$TMP/binfmt"
  touch "$TMP/binfmt/qemu-arm"
  export PANTHEON_BINFMT="$TMP/binfmt"
}

teardown() { rm -rf "$TMP"; }

@test "dry run builds the pinned source in the pinned armhf container" {
  run "$REPO/hephaestus/libhybris.sh" --out "$TMP/out" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"--platform linux/arm/v7"* ]]
  [[ "$output" == *"debian@sha256:a6a49c76a9f57125e5351d1fabd20e68b6ee5a0d4a2346dc95e793f240f081c9"* ]]
  [[ "$output" == *"https://github.com/droidian/libhybris 9cfe3f583156881f5971b158011a197ca5a0f6df"* ]]
  [[ "$output" == *"$TMP/out:/out"* ]]
}

@test "refuses to start without ARM emulation and says what to install" {
  rm "$TMP/binfmt/qemu-arm"
  run "$REPO/hephaestus/libhybris.sh" --out "$TMP/out" --dry-run
  [ "$status" -eq 1 ]
  [[ "$output" == *"qemu-user-static"* ]]
}

@test "the build turns off the 64-bit off_t and time_t ABI in debian/rules" {
  mkdir -p "$TMP/src/debian"
  printf 'export DEB_BUILD_MAINT_OPTIONS=hardening=-stackprotectorstrong\n' >"$TMP/src/debian/rules"
  PANTHEON_PATCH_ONLY="$TMP/src" run "$REPO/hephaestus/libhybris-build.sh"
  [ "$status" -eq 0 ]
  grep -qx 'export DEB_BUILD_MAINT_OPTIONS=hardening=-stackprotectorstrong abi=-lfs,-time64' "$TMP/src/debian/rules"
}

@test "the build stops when debian/rules no longer has the line it patches" {
  mkdir -p "$TMP/src/debian"
  printf 'export DEB_BUILD_MAINT_OPTIONS=hardening=+all\n' >"$TMP/src/debian/rules"
  PANTHEON_PATCH_ONLY="$TMP/src" run "$REPO/hephaestus/libhybris-build.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *"debian/rules"* ]]
}
