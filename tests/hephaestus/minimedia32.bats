#!/usr/bin/env bats
# shellcheck disable=SC2016 # the fakes below keep $ literal on purpose
# hephaestus/minimedia32.sh builds a 32-bit minimediaservice (the camera service) from a Halium
# source tree, for phones whose vendor has only a 32-bit gralloc mapper, and packages it with the
# 32-bit libraries the Halium image lacks.

bats_require_minimum_version 1.5.0

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  SCRIPT="$REPO/hephaestus/minimedia32.sh"
  T="$(mktemp -d)"
}

teardown() { rm -rf "$T"; }

@test "the build makes droidmedia's minimediaservice 32-bit on every Android version" {
  mkdir -p "$T/src"
  cat >"$T/src/Android.mk" <<'EOF'
LOCAL_MODULE := minimediaservice
ifeq ($(shell test $(ANDROID_MAJOR) -le 11 && echo true),true)
ifeq ($(strip $(DROIDMEDIA_32)), true)
LOCAL_32_BIT_ONLY := true
endif
endif
include $(BUILD_EXECUTABLE)
EOF
  PANTHEON_PATCH_ONLY="$T/src" run "$SCRIPT"
  [ "$status" -eq 0 ]
  grep -qx 'LOCAL_MULTILIB := 32' "$T/src/Android.mk"
  run ! grep -q DROIDMEDIA_32 "$T/src/Android.mk"
  grep -qx 'include $(BUILD_EXECUTABLE)' "$T/src/Android.mk"
}

@test "dry run builds only minimediaservice, capped so the PC keeps working" {
  mkdir -p "$T/tree/build" && touch "$T/tree/build/envsetup.sh" "$T/rootfs.img"
  run "$SCRIPT" --tree "$T/tree" --image "$T/rootfs.img" --out "$T/out" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"m -j6 minimediaservice"* ]]
  [[ "$output" == *"MemoryMax=8500M"* ]]
  [[ "$output" == *"CPUQuota=680%"* ]]
}

@test "refuses a folder that is not a Halium source tree" {
  mkdir -p "$T/tree" && touch "$T/rootfs.img"
  run "$SCRIPT" --tree "$T/tree" --image "$T/rootfs.img" --out "$T/out" --dry-run
  [ "$status" -eq 1 ]
  [[ "$output" == *"not a Halium source tree"* ]]
}

@test "packages the service and only the 32-bit libraries the Halium image lacks" {
  p="$T/product/system"
  mkdir -p "$p/bin" "$p/lib" "$T/bin"
  echo elf >"$p/bin/minimediaservice"
  for l in liba.so libb.so libc2.so; do echo "$l" >"$p/lib/$l"; done
  printf 'liba.so\nlibb.so\n' >"$p/bin/minimediaservice.needed"
  printf 'libc2.so\n' >"$p/lib/libb.so.needed"
  printf 'liba.so\n' >"$T/image-libs"
  # fake readelf: prints NEEDED entries from FILE.needed
  printf '#!/bin/sh\n[ -f "$2.needed" ] && sed "s/.*/ 0x1 (NEEDED) Shared library: [&]/" "$2.needed"\nexit 0\n' >"$T/bin/readelf"
  chmod +x "$T/bin/readelf"
  READELF="$T/bin/readelf" IMAGE_LIBS="$T/image-libs" PANTHEON_PACKAGE_ONLY="$T/product" \
    run "$SCRIPT" --out "$T/out"
  [ "$status" -eq 0 ]
  deb="$(ls "$T/out"/pantheon-minimedia32_*_armhf.deb)"
  mkdir "$T/x" && (cd "$T/x" && ar x "$deb" && tar -xf data.tar.gz && tar -xf control.tar.gz)
  [ -x "$T/x/usr/lib/pantheon/system32/bin/minimediaservice" ]
  [ -f "$T/x/usr/lib/pantheon/system32/lib/libb.so" ]
  [ -f "$T/x/usr/lib/pantheon/system32/lib/libc2.so" ]
  [ ! -e "$T/x/usr/lib/pantheon/system32/lib/liba.so" ]
  grep -qx 'Package: pantheon-minimedia32' "$T/x/control"
  grep -qx 'Architecture: armhf' "$T/x/control"
}
