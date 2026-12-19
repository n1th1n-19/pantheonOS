#!/usr/bin/env bats
# isis/restore.sh flashes one verified partition image back with odin4, only after typed confirmation.

load helpers/common

setup() {
  isis_setup
  "$ISIS/backup.sh" --out "$OUT" >/dev/null
  D="$(backup_dir)"
}
teardown() { isis_teardown; }

@test "flashes after the partition name is typed" {
  run bash -c "echo boot | '$ISIS/restore.sh' '$D' boot"
  [ "$status" -eq 0 ]
  grep -q -- "-a " "$FAKE_PHONE/odin4.log"
  grep -qx "boot.img" "$FAKE_PHONE/odin4.log"
}

@test "flashes in one odin4 session after the phone reaches download mode" {
  run bash -c "echo boot | '$ISIS/restore.sh' '$D' boot"
  [ "$status" -eq 0 ]
  [ -e "$FAKE_PHONE/odin4-list.log" ]
  run grep -c -- "--check-only" "$FAKE_PHONE/odin4.log"
  [ "$output" = 0 ]
}

@test "gives up without flashing when the phone never reaches download mode" {
  FAKE_NO_DOWNLOAD=1 ISIS_WAIT_SECONDS=2 run bash -c "echo boot | '$ISIS/restore.sh' '$D' boot"
  [ "$status" -eq 1 ]
  [ ! -e "$FAKE_PHONE/odin4.log" ]
}

@test "prints the exact odin4 command before asking" {
  run bash -c "echo no | '$ISIS/restore.sh' '$D' boot"
  [[ "$output" == *"odin4 -a"* ]]
}

@test "aborts without flashing when the typed name does not match" {
  run bash -c "echo yes | '$ISIS/restore.sh' '$D' boot"
  [ "$status" -eq 1 ]
  [ ! -e "$FAKE_PHONE/odin4.log" ]
}

@test "aborts when there is no input" {
  run bash -c "'$ISIS/restore.sh' '$D' boot </dev/null"
  [ "$status" -eq 1 ]
  [ ! -e "$FAKE_PHONE/odin4.log" ]
}

@test "always refuses bootloader partitions" {
  run bash -c "echo bota | '$ISIS/restore.sh' '$D' bota --allow-identity"
  [ "$status" -eq 1 ]
  [[ "$output" == *"bootloader"* ]]
  [ ! -e "$FAKE_PHONE/odin4.log" ]
}

@test "refuses identity partitions without --allow-identity" {
  run bash -c "echo efs | '$ISIS/restore.sh' '$D' efs"
  [ "$status" -eq 1 ]
  [[ "$output" == *"--allow-identity"* ]]
  [ ! -e "$FAKE_PHONE/odin4.log" ]
}

@test "restores an identity partition with --allow-identity and confirmation" {
  run bash -c "echo efs | '$ISIS/restore.sh' '$D' efs --allow-identity"
  [ "$status" -eq 0 ]
  grep -qx "efs.img" "$FAKE_PHONE/odin4.log"
}

@test "refuses an image whose hash no longer matches" {
  printf 'tampered' >>"$D/boot.img"
  run bash -c "echo boot | '$ISIS/restore.sh' '$D' boot"
  [ "$status" -eq 1 ]
  [ ! -e "$FAKE_PHONE/odin4.log" ]
}

@test "refuses a partition that is not in the backup" {
  run bash -c "echo nope | '$ISIS/restore.sh' '$D' nope"
  [ "$status" -eq 1 ]
}

@test "dry run prints the command and flashes nothing" {
  run "$ISIS/restore.sh" "$D" boot --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"odin4 -a"* ]]
  [ ! -e "$FAKE_PHONE/odin4.log" ]
}
