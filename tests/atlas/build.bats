#!/usr/bin/env bats
# atlas/build.sh builds a phone's kernel from pinned sources in a container. Dry runs print every step.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  WORK="$(mktemp -d)"
}

teardown() { rm -rf "$WORK"; }

@test "dry run fetches the pinned kernel commit and fragments" {
  run "$REPO/atlas/build.sh" --device f13 --work "$WORK" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"https://github.com/physwizz/E135-U-s5"* ]]
  [[ "$output" == *"0c886fff8404638732b221c54b2af1c42d71e607"* ]]
  [[ "$output" == *"ffe6901f570be9950f086a954beee6f3168cab92"* ]]
}

@test "dry run configures, checks and builds in order" {
  run "$REPO/atlas/build.sh" --device f13 --work "$WORK" --dry-run
  [ "$status" -eq 0 ]
  cfg=$(grep -n "exynos850-m13dd_defconfig" <<<"$output" | head -1 | cut -d: -f1)
  merge=$(grep -n "merge_config.sh" <<<"$output" | head -1 | cut -d: -f1)
  check=$(grep -n "mer_verify_kernel_config" <<<"$output" | head -1 | cut -d: -f1)
  build=$(grep -n "make O=" <<<"$output" | tail -1 | cut -d: -f1)
  [ "$cfg" -lt "$merge" ] && [ "$merge" -lt "$check" ] && [ "$check" -lt "$build" ]
  [[ "$output" == *"halium.config"*"droidian.config"*"pantheon.config"* ]]
  [[ "$output" == *"PLATFORM_VERSION=14"* ]]
}

@test "dry run changes nothing on disk" {
  "$REPO/atlas/build.sh" --device f13 --work "$WORK" --dry-run >/dev/null
  [ -z "$(ls -A "$WORK")" ]
}

@test "dry run with a stock boot image also packs a boot image" {
  run "$REPO/atlas/build.sh" --device f13 --work "$WORK" --stock-boot /tmp/stock.img --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"pack-boot.sh /tmp/stock.img"* ]]
}

@test "a device without a kernel file is refused" {
  run "$REPO/atlas/build.sh" --device nosuchphone --work "$WORK" --dry-run
  [ "$status" -eq 1 ]
  [[ "$output" == *"kernel.toml"* ]]
}

@test "rejects unknown options" {
  run "$REPO/atlas/build.sh" --bogus
  [ "$status" -eq 2 ]
}

@test "dry run applies the phone's kernel patches before configuring" {
  run "$REPO/atlas/build.sh" --device f13 --work "$WORK" --dry-run
  [ "$status" -eq 0 ]
  patch=$(grep -n "apply-patches.sh" <<<"$output" | head -1 | cut -d: -f1)
  cfg=$(grep -n "exynos850-m13dd_defconfig" <<<"$output" | head -1 | cut -d: -f1)
  [ -n "$patch" ] && [ "$patch" -lt "$cfg" ]
  [[ "$output" == *"devices/f13/kernel/patches"* ]]
}
