#!/usr/bin/env bats
# isis/backup.sh copies every partition from the phone and proves each copy matches the phone.

bats_require_minimum_version 1.5.0
load helpers/common

setup() { isis_setup; }
teardown() { isis_teardown; }

@test "backs up every partition except the skip list, with matching hashes" {
  run "$ISIS/backup.sh" --out "$OUT"
  [ "$status" -eq 0 ]
  d="$(backup_dir)"
  [ -f "$d/boot.img" ]
  [ -f "$d/efs.img" ]
  [ -f "$d/bota.img" ]
  [ ! -e "$d/userdata.img" ]
  [ ! -e "$d/mmcblk0.img" ]
  cmp "$d/boot.img" "$FAKE_PHONE/partitions/boot"
  (cd "$d" && sha256sum -c SHA256SUMS)
}

@test "picks the device file from the phone model" {
  run "$ISIS/backup.sh" --out "$OUT"
  [ "$status" -eq 0 ]
  [[ "$output" == *"devices/f13/device.toml"* ]]
}

@test "names the folder after serial and date and writes a manifest" {
  "$ISIS/backup.sh" --out "$OUT"
  d="$(backup_dir)"
  [[ "$(basename "$d")" == RZTEST123-* ]]
  grep -q '"serial": "RZTEST123"' "$d/manifest.json"
  grep -q '"bootloader": "E135FXXSEEZE2"' "$d/manifest.json"
  grep -q '"name": "boot"' "$d/manifest.json"
}

@test "makes the backup folder private" {
  "$ISIS/backup.sh" --out "$OUT"
  d="$(backup_dir)"
  [ "$(stat -c %a "$d")" = "700" ]
}

@test "survives a USB drop in the middle of a partition" {
  FAKE_FLAKY_ONCE=boot run "$ISIS/backup.sh" --out "$OUT"
  [ "$status" -eq 0 ]
  [[ "$output" == *"retry"* ]]
  cmp "$(backup_dir)/boot.img" "$FAKE_PHONE/partitions/boot"
}

@test "compresses chunks on the phone (raw streams of some data drop the USB link)" {
  "$ISIS/backup.sh" --out "$OUT"
  grep -q 'bs=1M skip=0 count=16 2>/dev/null | gzip -1' "$FAKE_PHONE/adb.log"
}

@test "falls back to base64 when compressed transfers keep dropping" {
  FAKE_FAIL_GZIP=boot run "$ISIS/backup.sh" --out "$OUT"
  [ "$status" -eq 0 ]
  cmp "$(backup_dir)/boot.img" "$FAKE_PHONE/partitions/boot"
  grep -q 'count=16 2>/dev/null | base64' "$FAKE_PHONE/adb.log"
}

@test "assembles partitions larger than one chunk exactly" {
  head -c $((5 * 1024 * 1024 / 2)) /dev/urandom >"$FAKE_PHONE/partitions/super"
  ISIS_CHUNK_MB=1 run "$ISIS/backup.sh" --out "$OUT"
  [ "$status" -eq 0 ]
  cmp "$(backup_dir)/super.img" "$FAKE_PHONE/partitions/super"
  [ "$(grep -c 'bs=1M skip=2 count=1 2>/dev/null' "$FAKE_PHONE/adb.log")" -ge 1 ]
}

@test "stops with an error when a copy does not match the phone" {
  FAKE_CORRUPT=boot ISIS_RETRIES=2 run "$ISIS/backup.sh" --out "$OUT"
  [ "$status" -eq 1 ]
  [[ "$output" == *"boot"* ]]
  [[ "$output" == *"mismatch"* ]]
}

@test "dry run lists partitions and the total, and writes nothing" {
  run "$ISIS/backup.sh" --dry-run --out "$OUT"
  [ "$status" -eq 0 ]
  [[ "$output" == *"boot"* ]]
  [[ "$output" == *"total"* ]]
  [[ "$output" == *"skip"*"userdata"* ]]
  [ ! -e "$OUT" ]
  run ! grep -q "dd if=" "$FAKE_PHONE/adb.log"
}

@test "refuses when the disk is too small" {
  ISIS_FREE_BYTES=10 run "$ISIS/backup.sh" --out "$OUT"
  [ "$status" -eq 1 ]
  [[ "$output" == *"space"* ]]
  [ ! -e "$OUT" ] || [ -z "$(ls -A "$OUT")" ]
}

@test "refuses an output folder inside the repository" {
  run "$ISIS/backup.sh" --out "$REPO/backups"
  [ "$status" -eq 1 ]
  [[ "$output" == *"repository"* ]]
  [ ! -e "$REPO/backups" ]
}

@test "--with-data adds a tar of /data/debian and /data/adb" {
  "$ISIS/backup.sh" --with-data --out "$OUT"
  d="$(backup_dir)"
  tar -tf "$d/data.tar" | grep -q 'debian/marker'
  grep -q 'data.tar' "$d/SHA256SUMS"
  [ ! -e "$FAKE_PHONE/tmp/isis-data.tar" ]
}

@test "an unknown phone falls back to the template and says so" {
  echo "SM-X999" >"$FAKE_PHONE/props/ro.product.model"
  run "$ISIS/backup.sh" --dry-run --out "$OUT"
  [ "$status" -eq 0 ]
  [[ "$output" == *"_template"* ]]
}

@test "--device chooses the device file explicitly" {
  echo "SM-X999" >"$FAKE_PHONE/props/ro.product.model"
  run "$ISIS/backup.sh" --device f13 --dry-run --out "$OUT"
  [ "$status" -eq 0 ]
  [[ "$output" == *"devices/f13/device.toml"* ]]
}

@test "rejects unknown options" {
  run "$ISIS/backup.sh" --bogus
  [ "$status" -eq 2 ]
}
