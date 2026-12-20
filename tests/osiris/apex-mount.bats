#!/usr/bin/env bats
# osiris/rootfs/overlay/usr/lib/pantheon/apex-mount.sh mounts the payload of every APEX in the
# Halium system image under /android/apex, so libhybris finds bionic and the other APEX libraries
# on the host side. Droidian's own mounter only handles flattened APEXes.

bats_require_minimum_version 1.5.0

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  SCRIPT="$REPO/osiris/rootfs/overlay/usr/lib/pantheon/apex-mount.sh"
  T="$(mktemp -d)"
  mkdir -p "$T/android/system/apex" "$T/cache"
  export PANTHEON_ANDROID_ROOT="$T/android" PANTHEON_APEX_CACHE="$T/cache" PANTHEON_DRY_MOUNT=1
  make_apex com.android.runtime runtime-payload
  make_apex com.android.i18n i18n-payload
}

teardown() { rm -rf "$T"; }

# make_apex NAME CONTENT: an .apex (a zip) whose apex_payload.img holds CONTENT
make_apex() {
  python3 -I -c 'import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w") as z:
    z.writestr("apex_manifest.pb", b"")
    z.writestr("apex_payload.img", sys.argv[2])' "$T/android/system/apex/$1.apex" "$2"
}

@test "extracts each APEX payload and mounts it read-only under /android/apex" {
  run "$SCRIPT"
  [ "$status" -eq 0 ]
  [ "$(cat "$T/cache/com.android.runtime.img")" = runtime-payload ]
  [ "$(cat "$T/cache/com.android.i18n.img")" = i18n-payload ]
  [[ "$output" == *"mount -o ro,loop $T/cache/com.android.runtime.img $T/android/apex/com.android.runtime"* ]]
  [[ "$output" == *"mount -o ro,loop $T/cache/com.android.i18n.img $T/android/apex/com.android.i18n"* ]]
  [ -d "$T/android/apex/com.android.runtime" ]
}

@test "reuses a payload extracted earlier from the same APEX" {
  "$SCRIPT" >/dev/null
  echo kept >"$T/cache/com.android.runtime.img"
  touch -d '+1 hour' "$T/cache/com.android.runtime.img"
  run "$SCRIPT"
  [ "$status" -eq 0 ]
  [ "$(cat "$T/cache/com.android.runtime.img")" = kept ]
}

@test "extracts again when the APEX is newer than the cached payload" {
  "$SCRIPT" >/dev/null
  touch -d '-1 hour' "$T/cache/com.android.runtime.img"
  run "$SCRIPT"
  [ "$(cat "$T/cache/com.android.runtime.img")" = runtime-payload ]
}

@test "includes APEXes from system_ext" {
  mkdir -p "$T/android/system_ext/apex"
  python3 -I -c 'import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w") as z: z.writestr("apex_payload.img", "vndk")' "$T/android/system_ext/apex/com.android.vndk.v34.apex"
  run "$SCRIPT"
  [ "$status" -eq 0 ]
  [[ "$output" == *"$T/android/apex/com.android.vndk.v34"* ]]
}

@test "skips compressed APEXes (.capex) and says so" {
  touch "$T/android/system/apex/com.android.art.capex"
  run "$SCRIPT"
  [ "$status" -eq 0 ]
  [[ "$output" == *"com.android.art.capex"*"compressed"* ]]
}

@test "fails when the system image has no APEX folder" {
  rm -rf "$T/android/system/apex"
  run "$SCRIPT"
  [ "$status" -eq 1 ]
  [[ "$output" == *"no APEX"* ]]
}

@test "keeps the container's own /apex mounts off the host" {
  # Android init in the container mounts a tmpfs on its bind of /apex; on a shared mount that
  # tmpfs propagates back and hides the payloads from libhybris.
  run "$SCRIPT"
  [ "$status" -eq 0 ]
  [[ "$output" == *"mount -t tmpfs -o mode=755 apex $T/android/apex"* ]]
  [[ "$output" == *"mount --make-private $T/android/apex"* ]]
}

@test "the service mounts after the container starts" {
  # lxc-android's pre-start hook mounts a fresh tmpfs on /apex; mounting before it hides the payloads.
  unit="$REPO/osiris/rootfs/overlay/etc/systemd/system/pantheon-apex.service"
  grep -qx "After=android-mount.service lxc@android.service" "$unit"
  run ! grep -q "Before=lxc@android.service" "$unit"
  run ! grep -q "RequiredBy=lxc@android.service" "$unit"
}
