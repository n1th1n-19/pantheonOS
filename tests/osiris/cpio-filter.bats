#!/usr/bin/env bats
# osiris/cpio_filter.py drops named paths from a newc cpio archive (an initramfs) and keeps every
# other entry byte for byte, including owners and device nodes it could not recreate unpacked.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  mkdir -p "$TMP/src/usr/lib/udev/hwdb.d" "$TMP/src/bin"
  echo keep >"$TMP/src/bin/tool"
  echo drop >"$TMP/src/usr/lib/udev/hwdb.d/20-pci-vendor-model.hwdb"
  echo also >"$TMP/src/usr/lib/udev/hwdb.d/20-OUI.hwdb"
  ln -s tool "$TMP/src/bin/link"
  (cd "$TMP/src" && find . | sort | cpio -o -H newc --quiet >"$TMP/in.cpio")
}

teardown() { rm -rf "$TMP"; }

@test "drops the named entries and keeps the rest" {
  python3 "$REPO/osiris/cpio_filter.py" "$TMP/in.cpio" "$TMP/out.cpio" \
    usr/lib/udev/hwdb.d/20-pci-vendor-model.hwdb usr/lib/udev/hwdb.d/20-OUI.hwdb
  list="$(cpio -it --quiet <"$TMP/out.cpio")"
  [[ "$list" == *"bin/tool"* ]]
  [[ "$list" == *"bin/link"* ]]
  [[ "$list" != *"pci-vendor"* ]]
  [[ "$list" != *"OUI"* ]]
}

@test "kept entries are identical, symlinks included" {
  python3 "$REPO/osiris/cpio_filter.py" "$TMP/in.cpio" "$TMP/out.cpio" usr/lib/udev/hwdb.d/20-OUI.hwdb
  mkdir "$TMP/x" && (cd "$TMP/x" && cpio -id --quiet <"$TMP/out.cpio")
  [ "$(cat "$TMP/x/bin/tool")" = keep ]
  [ "$(readlink "$TMP/x/bin/link")" = tool ]
  [ "$(cat "$TMP/x/usr/lib/udev/hwdb.d/20-pci-vendor-model.hwdb")" = drop ]
}

@test "the output ends with a cpio trailer" {
  python3 "$REPO/osiris/cpio_filter.py" "$TMP/in.cpio" "$TMP/out.cpio"
  grep -qa 'TRAILER!!!' "$TMP/out.cpio"
  cmp <(cpio -it --quiet <"$TMP/in.cpio") <(cpio -it --quiet <"$TMP/out.cpio")
}
