#!/usr/bin/env bats
# osiris/bootimg.sh makes PantheonOS's boot.img: the Atlas kernel with Droidian's Halium ramdisk,
# packed into the phone's stock boot image.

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
  head -c 50000 /dev/urandom >ramdisk.old
  head -c 20000 /dev/urandom >dtb
  python3 "$ATLAS_TOOLS/mkbootimg/mkbootimg.py" --header_version 2 --kernel kernel.old --ramdisk ramdisk.old \
    --dtb dtb --pagesize 2048 --base 0 --kernel_offset 0x10008000 --ramdisk_offset 0x11000000 \
    --tags_offset 0x10000100 --dtb_offset 0x10000000 --os_version 14.0.0 --os_patch_level 2026-05 \
    --board TESTBOARD --cmdline "androidboot.hardware=test" --output stock.img
  python3 "$ATLAS_TOOLS/avb/avbtool.py" add_hash_footer --image stock.img --partition_name boot \
    --partition_size 2097152 --algorithm NONE
  head -c 400000 /dev/urandom >Image
  # A stand-in for the Droidian package, with the ramdisk at the same path.
  mkdir -p pkg/usr/lib/aarch64-linux-gnu/halium-generic-initramfs rd/usr/lib/udev/hwdb.d rd/scripts
  echo init >rd/init
  echo halium >rd/scripts/halium
  head -c 70000 /dev/urandom >rd/usr/lib/udev/hwdb.d/20-pci-vendor-model.hwdb
  head -c 50000 /dev/urandom >rd/usr/lib/udev/hwdb.d/20-OUI.hwdb
  (cd rd && find . | sort | cpio -o -H newc --quiet | gzip) \
    >pkg/usr/lib/aarch64-linux-gnu/halium-generic-initramfs/initrd.img-halium-generic
  tar -cJf data.tar.xz -C pkg ./usr
  echo 2.0 >debian-binary
  tar -cJf control.tar.xz debian-binary
  ar rc initramfs.deb debian-binary control.tar.xz data.tar.xz
  sha=$(sha256sum initramfs.deb | cut -d' ' -f1)
  printf 'halium-initramfs|file://%s/initramfs.deb|%s\n' "$TMP" "$sha" >lock
}

teardown() { rm -rf "$TMP"; }

@test "packs the Atlas kernel with the Halium ramdisk" {
  run env OSIRIS_LOCK="$TMP/lock" "$REPO/osiris/bootimg.sh" --stock-boot stock.img --kernel Image --out boot.img
  [ "$status" -eq 0 ]
  python3 "$ATLAS_TOOLS/mkbootimg/unpack_bootimg.py" --boot_img boot.img --out out >/dev/null
  cmp out/kernel Image
  # xz with CRC32 checks, the only kind the kernel's xz decoder reads
  xz -lv out/ramdisk | grep -q "CRC32"
  list="$(xz -dc out/ramdisk | cpio -it --quiet)"
  [[ "$list" == *"scripts/halium"* ]]
  [[ "$list" == *"init"* ]]
  # PCI and network vendor name databases are useless on a phone and push the image past 44 MiB
  [[ "$list" != *"pci-vendor-model"* ]]
  [[ "$list" != *"OUI.hwdb"* ]]
}

@test "refuses a ramdisk package that does not match its pinned hash" {
  sed -i 's/|[0-9a-f]\{64\}$/|0000000000000000000000000000000000000000000000000000000000000000/' lock
  run env OSIRIS_LOCK="$TMP/lock" "$REPO/osiris/bootimg.sh" --stock-boot stock.img --kernel Image --out boot.img
  [ "$status" -ne 0 ]
  [ ! -e boot.img ]
}
