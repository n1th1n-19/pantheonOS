#!/usr/bin/env bats
# osiris/install.sh writes PantheonOS to a Samsung phone in download mode: boot.img and userdata.img
# in one odin4 session, only after a verified Isis backup and the typed word "wipe".

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  export FAKE_PHONE="$TMP"
  mkdir -p "$TMP/bin" "$TMP/backup"
  cp "$REPO/tests/isis/helpers/fake-odin4" "$TMP/bin/odin4"
  chmod +x "$TMP/bin/odin4"
  export PATH="$TMP/bin:$PATH" PANTHEON_USB_SETTLE=0 OSIRIS_WAIT_SECONDS=2
  head -c 4096 /dev/urandom >"$TMP/boot.img"
  head -c 8192 /dev/urandom >"$TMP/userdata.img"
  head -c 1000 /dev/urandom >"$TMP/backup/boot.img"
  (cd "$TMP/backup" && sha256sum boot.img >SHA256SUMS)
}

teardown() { rm -rf "$TMP"; }

install_args() { echo "--backup $TMP/backup --boot $TMP/boot.img --userdata $TMP/userdata.img"; }

@test "flashes boot.img and userdata.img in one session after typing wipe" {
  run bash -c "echo wipe | '$REPO/osiris/install.sh' $(install_args)"
  [ "$status" -eq 0 ]
  grep -qx "boot.img" "$TMP/odin4.log"
  grep -qx "userdata.img" "$TMP/odin4.log"
  [ "$(grep -c -- '-a ' "$TMP/odin4.log")" -eq 1 ]
  grep -q -- "--reboot" "$TMP/odin4.log"
}

@test "puts userdata.img first, so a name the phone rejects stops before anything is written" {
  run bash -c "echo wipe | '$REPO/osiris/install.sh' $(install_args)"
  [ "$status" -eq 0 ]
  [ "$(grep -xE 'boot.img|userdata.img' "$TMP/odin4.log" | head -n1)" = userdata.img ]
}

@test "says plainly that Android and all data are erased" {
  run bash -c "echo no | '$REPO/osiris/install.sh' $(install_args)"
  [[ "$output" == *"erases"* ]]
  [[ "$output" == *"Android"* ]]
}

@test "flashes nothing unless wipe is typed" {
  run bash -c "echo yes | '$REPO/osiris/install.sh' $(install_args)"
  [ "$status" -eq 1 ]
  [ ! -e "$TMP/odin4.log" ]
}

@test "refuses without a backup that verifies" {
  echo tampered >>"$TMP/backup/boot.img"
  run bash -c "echo wipe | '$REPO/osiris/install.sh' $(install_args)"
  [ "$status" -eq 1 ]
  [[ "$output" == *"backup"* ]]
  [ ! -e "$TMP/odin4.log" ]
}

@test "refuses a missing image" {
  rm "$TMP/userdata.img"
  run bash -c "echo wipe | '$REPO/osiris/install.sh' $(install_args)"
  [ "$status" -eq 1 ]
  [ ! -e "$TMP/odin4.log" ]
}

@test "gives up without flashing when the phone never reaches download mode" {
  FAKE_NO_DOWNLOAD=1 run bash -c "echo wipe | '$REPO/osiris/install.sh' $(install_args)"
  [ "$status" -eq 1 ]
  [ ! -e "$TMP/odin4.log" ]
}

@test "dry run prints the plan and flashes nothing" {
  run "$REPO/osiris/install.sh" --backup "$TMP/backup" --boot "$TMP/boot.img" --userdata "$TMP/userdata.img" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"odin4 -a"* ]]
  [ ! -e "$TMP/odin4.log" ]
}
