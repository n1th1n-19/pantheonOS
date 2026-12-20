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
