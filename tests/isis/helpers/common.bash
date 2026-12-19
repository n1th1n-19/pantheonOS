# Shared setup for Isis tests: a fake phone, fake adb/odin4 on PATH and a scratch output folder.

isis_setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  ISIS="$REPO/isis"
  TMP="$(mktemp -d)"
  export FAKE_PHONE="$TMP/phone"
  OUT="$TMP/backups"

  mkdir -p "$FAKE_PHONE/partitions" "$FAKE_PHONE/props" "$FAKE_PHONE/data/debian" "$FAKE_PHONE/data/adb" "$TMP/bin"
  printf 'boot-image-bytes' >"$FAKE_PHONE/partitions/boot"
  printf 'efs-identity' >"$FAKE_PHONE/partitions/efs"
  printf 'bootloader-a' >"$FAKE_PHONE/partitions/bota"
  printf 'vbmeta' >"$FAKE_PHONE/partitions/vbmeta"
  printf 'huge' >"$FAKE_PHONE/partitions/userdata"
  printf 'whole-disk' >"$FAKE_PHONE/partitions/mmcblk0"
  echo "RZTEST123" >"$FAKE_PHONE/serial"
  echo "SM-E135F" >"$FAKE_PHONE/props/ro.product.model"
  echo "samsung/m13dd/m13:14/UP1A/E135FXXSEEZE2:user/release-keys" >"$FAKE_PHONE/props/ro.build.fingerprint"
  echo "E135FXXSEEZE2" >"$FAKE_PHONE/props/ro.boot.bootloader"
  echo "rootfs" >"$FAKE_PHONE/data/debian/marker"

  cp "$BATS_TEST_DIRNAME/helpers/fake-adb" "$TMP/bin/adb"
  cp "$BATS_TEST_DIRNAME/helpers/fake-odin4" "$TMP/bin/odin4"
  chmod +x "$TMP/bin/adb" "$TMP/bin/odin4"
  export PATH="$TMP/bin:$PATH" PANTHEON_USB_SETTLE=0
  export ISIS_RETRY_DELAY=0
}

isis_teardown() {
  rm -rf "$TMP"
}

# Path of the single backup folder created under $OUT.
backup_dir() {
  local d
  d="$(find "$OUT" -mindepth 1 -maxdepth 1 -type d)"
  echo "$d"
}
