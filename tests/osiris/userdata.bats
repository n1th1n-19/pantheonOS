#!/usr/bin/env bats
# osiris/userdata.sh builds the phone's userdata image (ext4, sparse) holding rootfs.img and
# android-rootfs.img; osiris/sparse.py writes and reads Android's sparse image format.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  head -c 3000000 /dev/urandom >"$TMP/rootfs.img"
  head -c 2000000 /dev/urandom >"$TMP/android-rootfs.img"
}

teardown() { rm -rf "$TMP"; }

@test "sparse.py round-trips a file with data and holes exactly" {
  f="$TMP/holes.raw"
  truncate -s 8M "$f"
  printf 'start' | dd of="$f" conv=notrunc status=none
  head -c 100000 /dev/urandom | dd of="$f" bs=4096 seek=700 conv=notrunc status=none
  printf 'end' | dd of="$f" bs=1 seek=$((8 * 1024 * 1024 - 3)) conv=notrunc status=none
  python3 "$REPO/osiris/sparse.py" pack "$f" "$TMP/holes.simg"
  python3 "$REPO/osiris/sparse.py" unpack "$TMP/holes.simg" "$TMP/back.raw"
  cmp "$f" "$TMP/back.raw"
  # The sparse file skips the holes, so it is much smaller than the raw size.
  [ "$(stat -c %s "$TMP/holes.simg")" -lt 1000000 ]
}

@test "Google's simg2img expands our sparse image to the same bytes" {
  command -v simg2img >/dev/null || skip "simg2img not installed (CI installs android-sdk-libsparse-utils)"
  f="$TMP/holes.raw"
  truncate -s 4M "$f"
  head -c 70000 /dev/urandom | dd of="$f" bs=4096 seek=300 conv=notrunc status=none
  python3 "$REPO/osiris/sparse.py" pack "$f" "$TMP/h.simg"
  simg2img "$TMP/h.simg" "$TMP/h.back"
  cmp "$f" "$TMP/h.back"
}

@test "sparse images start with the Android sparse magic" {
  truncate -s 1M "$TMP/z.raw"
  python3 "$REPO/osiris/sparse.py" pack "$TMP/z.raw" "$TMP/z.simg"
  [ "$(head -c 4 "$TMP/z.simg" | od -An -tx1 | tr -d ' \n')" = "3aff26ed" ]
}

@test "builds a userdata image holding both images" {
  run "$REPO/osiris/userdata.sh" --size $((64 * 1024 * 1024)) --out "$TMP/out" "$TMP/rootfs.img" "$TMP/android-rootfs.img"
  [ "$status" -eq 0 ]
  python3 "$REPO/osiris/sparse.py" unpack "$TMP/out/userdata.img" "$TMP/fs.raw"
  [ "$(stat -c %s "$TMP/fs.raw")" -eq $((64 * 1024 * 1024)) ]
  debugfs -R "dump /rootfs.img $TMP/r" "$TMP/fs.raw" 2>/dev/null
  debugfs -R "dump /android-rootfs.img $TMP/a" "$TMP/fs.raw" 2>/dev/null
  cmp "$TMP/r" "$TMP/rootfs.img"
  cmp "$TMP/a" "$TMP/android-rootfs.img"
}

@test "the filesystem avoids ext4 features the 4.19 kernel cannot mount" {
  "$REPO/osiris/userdata.sh" --size $((64 * 1024 * 1024)) --out "$TMP/out" "$TMP/rootfs.img"
  python3 "$REPO/osiris/sparse.py" unpack "$TMP/out/userdata.img" "$TMP/fs.raw"
  features="$(dumpe2fs -h "$TMP/fs.raw" 2>/dev/null | grep -i 'features')"
  [[ "$features" != *orphan_file* ]]
  [[ "$features" != *metadata_csum_seed* ]]
  dumpe2fs -h "$TMP/fs.raw" 2>/dev/null | grep -q "volume name: *userdata"
  e2fsck -fn "$TMP/fs.raw" >/dev/null
}

@test "refuses files that do not fit" {
  run "$REPO/osiris/userdata.sh" --size $((4 * 1024 * 1024)) --out "$TMP/out" "$TMP/rootfs.img" "$TMP/android-rootfs.img"
  [ "$status" -ne 0 ]
  [ ! -e "$TMP/out/userdata.img" ]
}

@test "refuses a missing input file" {
  run "$REPO/osiris/userdata.sh" --size $((64 * 1024 * 1024)) --out "$TMP/out" "$TMP/nope.img"
  [ "$status" -ne 0 ]
}
