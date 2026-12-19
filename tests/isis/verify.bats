#!/usr/bin/env bats
# isis/verify.sh re-checks a backup folder against its SHA256SUMS.

load helpers/common

setup() {
  isis_setup
  "$ISIS/backup.sh" --out "$OUT" >/dev/null
  D="$(backup_dir)"
}
teardown() { isis_teardown; }

@test "passes on an untouched backup" {
  run "$ISIS/verify.sh" "$D"
  [ "$status" -eq 0 ]
  [[ "$output" == *"OK"* ]]
}

@test "fails and names the file when an image changed" {
  printf 'tampered' >>"$D/boot.img"
  run "$ISIS/verify.sh" "$D"
  [ "$status" -eq 1 ]
  [[ "$output" == *"boot.img"* ]]
}

@test "fails when an image is missing" {
  rm "$D/efs.img"
  run "$ISIS/verify.sh" "$D"
  [ "$status" -eq 1 ]
  [[ "$output" == *"efs.img"* ]]
}

@test "fails when the folder has no SHA256SUMS" {
  rm "$D/SHA256SUMS"
  run "$ISIS/verify.sh" "$D"
  [ "$status" -eq 1 ]
}
