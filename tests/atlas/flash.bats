#!/usr/bin/env bats
# atlas/flash.sh flashes a built boot.img with odin4, only after the user types "boot".

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  export FAKE_PHONE="$TMP"
  mkdir -p "$TMP/bin"
  cp "$REPO/tests/isis/helpers/fake-odin4" "$TMP/bin/odin4"
  chmod +x "$TMP/bin/odin4"
  export PATH="$TMP/bin:$PATH"
  head -c 4096 /dev/urandom >"$TMP/boot.img"
}

teardown() { rm -rf "$TMP"; }

@test "flashes boot.img inside an AP tar after typing boot" {
  run bash -c "echo boot | '$REPO/atlas/flash.sh' '$TMP/boot.img'"
  [ "$status" -eq 0 ]
  grep -q -- "-a " "$TMP/odin4.log"
  grep -qx "boot.img" "$TMP/odin4.log"
}

@test "prints the odin4 command and the way back first" {
  run bash -c "echo no | '$REPO/atlas/flash.sh' '$TMP/boot.img'"
  [[ "$output" == *"odin4 -a"* ]]
  [[ "$output" == *"isis/restore.sh"* ]]
}

@test "does nothing unless boot is typed" {
  run bash -c "echo yes | '$REPO/atlas/flash.sh' '$TMP/boot.img'"
  [ "$status" -eq 1 ]
  [ ! -e "$TMP/odin4.log" ]
}

@test "checks the archive against the phone before flashing, and reboots after" {
  run bash -c "echo boot | '$REPO/atlas/flash.sh' '$TMP/boot.img'"
  [ "$status" -eq 0 ]
  grep -q -- "--check-only" "$TMP/odin4-check.log"
  grep -q -- "--reboot" "$TMP/odin4.log"
}

@test "stops when the archive does not match the phone" {
  FAKE_ODIN_CHECK_FAIL=1 run bash -c "echo boot | '$REPO/atlas/flash.sh' '$TMP/boot.img'"
  [ "$status" -eq 1 ]
  [ ! -e "$TMP/odin4.log" ]
}

@test "refuses a missing image" {
  run "$REPO/atlas/flash.sh" "$TMP/none.img"
  [ "$status" -eq 1 ]
}

@test "dry run flashes nothing" {
  run "$REPO/atlas/flash.sh" "$TMP/boot.img" --dry-run
  [ "$status" -eq 0 ]
  [ ! -e "$TMP/odin4.log" ]
}
