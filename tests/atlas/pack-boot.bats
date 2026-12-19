#!/usr/bin/env bats
# atlas/pack-boot.sh swaps the kernel inside a stock boot.img and keeps everything else.
# Uses the real mkbootimg and avbtool, fetched at their pinned commits (needs network the first time).

setup_file() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  export ATLAS_TOOLS="${ATLAS_TOOLS:-$HOME/.cache/pantheon/atlas/tools}"
  "$REPO/atlas/fetch.sh" "$ATLAS_TOOLS" mkbootimg avb >/dev/null
}

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  cd "$TMP" || exit 1
  head -c 300000 /dev/urandom >kernel.old
  head -c 400000 /dev/urandom >kernel.new
  head -c 50000 /dev/urandom >ramdisk
  head -c 20000 /dev/urandom >dtb
  python3 "$ATLAS_TOOLS/mkbootimg/mkbootimg.py" --header_version 2 --kernel kernel.old --ramdisk ramdisk \
    --dtb dtb --pagesize 2048 --base 0 --kernel_offset 0x10008000 --ramdisk_offset 0x11000000 \
    --tags_offset 0x10000100 --dtb_offset 0x10000000 --os_version 14.0.0 --os_patch_level 2026-05 \
    --board TESTBOARD --cmdline "androidboot.hardware=test loglevel=4" --output stock.img
  printf 'SEANDROIDENFORCE' >>stock.img
  python3 "$ATLAS_TOOLS/avb/avbtool.py" add_hash_footer --image stock.img --partition_name boot \
    --partition_size 2097152 --algorithm NONE
}

teardown() { rm -rf "$TMP"; }

unpack() { python3 "$ATLAS_TOOLS/mkbootimg/unpack_bootimg.py" --boot_img "$1" --out "$2" >/dev/null; }

@test "replaces only the kernel" {
  run "$REPO/atlas/pack-boot.sh" stock.img kernel.new new.img
  [ "$status" -eq 0 ]
  unpack new.img out
  cmp out/kernel kernel.new
  cmp out/ramdisk ramdisk
  cmp out/dtb dtb
}

@test "keeps the header fields and command line" {
  "$REPO/atlas/pack-boot.sh" stock.img kernel.new new.img
  info="$(python3 "$ATLAS_TOOLS/mkbootimg/unpack_bootimg.py" --boot_img new.img --out out)"
  [[ "$info" == *"androidboot.hardware=test loglevel=4"* ]]
  [[ "$info" == *"TESTBOARD"* ]]
  [[ "$info" == *"boot image header version: 2"* ]]
}

@test "fills the partition, keeps the Samsung magic and adds an unsigned footer" {
  "$REPO/atlas/pack-boot.sh" stock.img kernel.new new.img
  [ "$(stat -c %s new.img)" -eq 2097152 ]
  grep -qa SEANDROIDENFORCE new.img
  python3 "$ATLAS_TOOLS/avb/avbtool.py" info_image --image new.img | grep -q "Algorithm: *NONE"
}

@test "--ramdisk also replaces the ramdisk and keeps the command line" {
  head -c 60000 /dev/urandom >ramdisk.new
  run "$REPO/atlas/pack-boot.sh" stock.img kernel.new new.img --ramdisk ramdisk.new
  [ "$status" -eq 0 ]
  info="$(python3 "$ATLAS_TOOLS/mkbootimg/unpack_bootimg.py" --boot_img new.img --out out)"
  cmp out/kernel kernel.new
  cmp out/ramdisk ramdisk.new
  cmp out/dtb dtb
  [[ "$info" == *"androidboot.hardware=test loglevel=4"* ]]
}

@test "--ramdisk with a missing file is refused" {
  run "$REPO/atlas/pack-boot.sh" stock.img kernel.new new.img --ramdisk nope
  [ "$status" -ne 0 ]
  [ ! -e new.img ]
}

@test "refuses a kernel that does not fit the partition" {
  head -c 3000000 /dev/urandom >kernel.huge
  run "$REPO/atlas/pack-boot.sh" stock.img kernel.huge new.img
  [ "$status" -ne 0 ]
  [ ! -e new.img ]
}
