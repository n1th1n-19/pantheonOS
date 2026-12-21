#!/usr/bin/env bats
# devices/f13/rootfs: the F13's vendor is 32-bit only, so vndservicemanager must preload the 32-bit
# SELinux stub; Droidian's API 33 quirk preloads the 64-bit one and the service aborts.

bats_require_minimum_version 1.5.0

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  D="$REPO/devices/f13/rootfs"
}

@test "vndservicemanager preloads the 32-bit stub" {
  rc="$D/overlay/usr/lib/pantheon/f13/vndservicemanager.rc"
  grep -q 'setenv LD_PRELOAD /vendor/lib/libselinux_stubs.so' "$rc"
  run ! grep -q lib64 "$rc"
}

@test "setup.sh diverts Droidian's rc instead of overwriting a packaged file" {
  grep -q 'dpkg-divert --local --rename' "$D/setup.sh"
  grep -q 'droid-vendor-overlay/etc/init/vndservicemanager.rc' "$D/setup.sh"
}

@test "the 32-bit stub is bind-mounted into the container after android-mount" {
  f="$D/overlay/etc/systemd/system/android-mount.service.d/20-pantheon-selinux32.conf"
  grep -q 'ExecStartPost=/usr/bin/mount -o bind /android/system/lib/libselinux_stubs.so /var/lib/lxc/android/rootfs/vendor/lib/libselinux_stubs.so' "$f"
}

@test "setup.sh is valid shell" {
  sh -n "$D/setup.sh"
}

@test "audio uses the droid module for the F13's API 2.0 audio HAL" {
  # droid-modern routes with audio patches (HAL API 3.0+) and calls a NULL create_audio_patch here
  grep -q "pulseaudio-modules-droid-jb2q" "$D/setup.sh"
}

@test "PulseAudio finds Samsung's extended VNDK libraries in /vendor/lib/vndk first" {
  # the audio HAL needs get_dai_link and mixer_read_event_sec, which only those copies define
  conf="$D/overlay/etc/systemd/user/pulseaudio.service.d/20-pantheon-vendor-vndk.conf"
  grep -qx "Environment=HYBRIS_LD_LIBRARY_PATH=/vendor/lib/vndk:/vendor/lib:/system/lib:/odm/lib" "$conf"
}

@test "bluebinder gets the Bluetooth address from efs, where Android reads it" {
  # ro.bt.bdaddr_path names it, but getprop returns nothing inside bluebinder's sandbox
  s="$D/overlay/usr/bin/droid/droid-get-bt-address.sh"
  [ -x "$s" ]
  t="$(mktemp -d)"
  printf 'BC:F7:30:D0:CA:23\n' >"$t/bt_addr"
  BT_ADDR_FILE="$t/bt_addr" BT_BOARD_ADDRESS="$t/out/board-address" run "$s"
  [ "$status" -eq 0 ]
  [ "$(cat "$t/out/board-address")" = "BC:F7:30:D0:CA:23" ]
  printf 'garbage\n' >"$t/bt_addr"
  rm "$t/out/board-address"
  BT_ADDR_FILE="$t/bt_addr" BT_BOARD_ADDRESS="$t/out/board-address" run "$s"
  [ "$status" -ne 0 ]
  [ ! -e "$t/out/board-address" ]
  rm -rf "$t"
}

@test "setup.sh makes the Bluetooth address script executable in the image" {
  grep -q "chmod 755 /usr/bin/droid/droid-get-bt-address.sh" "$D/setup.sh"
}

@test "before bluebinder starts, it waits for the Bluetooth HAL and sets the HAL's address from efs" {
  # Droidian's waitforservice matches wlbtd, which runs before the HAL, so bluebinder could not
  # connect. At its first HCI open the HAL cannot read efs and falls back to this property, which
  # it otherwise fills with a random address that does not survive a reboot.
  # its own unit: bluebinder's DevicePolicy=strict would block /dev/null and lxc-attach
  c="$D/overlay/etc/systemd/system/bluebinder.service.d/20-pantheon-bt-address.conf"
  grep -qx "After=pantheon-bt-address.service" "$c"
  grep -qx "Wants=pantheon-bt-address.service" "$c"
  u="$D/overlay/etc/systemd/system/pantheon-bt-address.service"
  grep -qx "ExecStart=/usr/lib/pantheon/f13/bt-address-prop.sh" "$u"
  grep -qx "After=pantheon-apex.service lxc@android.service" "$u"
  s="$D/overlay/usr/lib/pantheon/f13/bt-address-prop.sh"
  t="$(mktemp -d)"
  printf 'BC:F7:30:D0:CA:23\n' >"$t/bt_addr"
  printf '#!/bin/sh\necho running\n' >"$t/running" && printf '#!/bin/sh\necho stopped\n' >"$t/stopped"
  chmod +x "$t/running" "$t/stopped"
  BT_ADDR_FILE="$t/bt_addr" GETPROP="$t/running" SETPROP="echo" run sh "$s"
  [ "$status" -eq 0 ]
  [ "$output" = "persist.service.bdroid.bdaddr BC:F7:30:D0:CA:23" ]
  BT_ADDR_FILE="$t/bt_addr" GETPROP="$t/stopped" SETPROP="echo" BT_HAL_WAIT=1 run sh "$s"
  [ "$status" -ne 0 ]
  [[ "$output" == *"vendor.bluetooth-1-0"* ]]
  printf 'x\n' >"$t/bt_addr"
  BT_ADDR_FILE="$t/bt_addr" GETPROP="$t/running" SETPROP="echo" run sh "$s"
  [ "$status" -ne 0 ]
  rm -rf "$t"
  grep -q "chmod 755 .*/usr/lib/pantheon/f13/bt-address-prop.sh" "$D/setup.sh"
}

@test "the 32-bit camera service and its libraries are laid over the container's /system" {
  # the F13's gralloc mapper is 32-bit only; a 64-bit minimediaservice aborts on the first frame
  # "-": without the package the mount fails, and the container must still start
  f="$D/overlay/etc/systemd/system/android-mount.service.d/30-pantheon-minimedia32.conf"
  grep -q 'ExecStartPost=-/usr/bin/mount -t overlay overlay -o ro,lowerdir=/usr/lib/pantheon/system32/bin:/var/lib/lxc/android/rootfs/system/bin /var/lib/lxc/android/rootfs/system/bin' "$f"
  grep -q 'ExecStartPost=-/usr/bin/mount -t overlay overlay -o ro,lowerdir=/usr/lib/pantheon/system32/lib:/var/lib/lxc/android/rootfs/system/lib /var/lib/lxc/android/rootfs/system/lib' "$f"
}

@test "pantheon-camera-env runs a camera client with the F13's library path" {
  # 32-bit runtime first (a 64-bit libicuuc otherwise), /system/lib before /vendor/lib (the
  # vendor's libcodec2_vndk has an older GraphicBufferMapper::lock)
  # shellcheck disable=SC2016 # the inner shell expands it
  run "$D/overlay/usr/bin/pantheon-camera-env" sh -c 'echo "$HYBRIS_LD_LIBRARY_PATH"'
  [ "$status" -eq 0 ]
  [ "$output" = "/android/apex/com.android.i18n/lib:/android/apex/com.android.runtime/lib/bionic:/system/lib:/vendor/lib/vndk:/vendor/lib:/odm/lib" ]
}

@test "setup.sh makes pantheon-camera-env executable in the image" {
  grep -q '/usr/bin/pantheon-camera-env' "$D/setup.sh"
}

@test "Asclepius knows the F13's touch panel, audio devices and cameras" {
  c="$D/overlay/etc/pantheon/asclepius.conf"
  grep -qx 'TOUCH_NAME=sec_touchscreen' "$c"
  grep -qx 'AUDIO_SINK=sink.primary-out' "$c"
  grep -qx 'AUDIO_SOURCE=source.droid' "$c"
  grep -qx 'CAMERAS="0 1"' "$c"
}
