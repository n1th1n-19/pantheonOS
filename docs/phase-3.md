# Phase 3: hardware on the F13

Phase 2 left a booting Debian with the Halium container and SSH over USB. Phase 3 brings up the
phone's parts one at a time: display, touch, charging, Wi-Fi, audio, microphone, Bluetooth, camera.

## Status (2026-12-20)

| Part | State | Notes |
|---|---|---|
| Wi-Fi | works | needs `wpasupplicant`; connect on `wlan0` explicitly (`nmcli device wifi connect SSID ifname wlan0`), the phone also has `swlan0` and `p2p0` |
| Display | works | `phoc` on the wlroots hwcomposer backend drives the 1080x2408 panel at 60 Hz (GLES 3.2 on the Mali-G52); `weston-simple-shm` shows its pattern on the screen |
| Touch, charging, audio, mic, Bluetooth, camera | not started | `bluebinder`, `lxc-net` and `sensorfwd` units fail at boot |

## Findings

### APEX payloads must be mounted on the host

Halium 14 ships its APEXes as `.apex` files. Droidian's `lxc-android` only mounts flattened APEXes,
so libhybris on the host could not find Android's bionic (`libc.so not found`). The rootfs now has
`pantheon-apex.service`, which extracts each `apex_payload.img` once into `/var/lib/pantheon/apex`
and mounts it read-only under `/android/apex`. It runs after the container starts, because
`lxc-android`'s pre-start hook mounts a fresh tmpfs on `/apex` (a link to `/android/apex`), and it
makes that tmpfs private so mounts made inside the container do not cover the payloads.

### vndservicemanager on a 32-bit vendor

Droidian's API 33 quirk starts `vndservicemanager` with the 64-bit SELinux stub preloaded. The F13's
vendor is 32-bit only, so the service aborted. `devices/f13/rootfs` diverts Droidian's init file and
preloads `/vendor/lib/libselinux_stubs.so` instead (build with `osiris/rootfs.sh --device f13`).

### libhybris on armhf trixie is built with 64-bit `off_t` and `time_t`

This blocked the display. Every Android library loaded through libhybris on the host saw empty
properties, and anything waiting for one (`WaitForProperty`, used by the hwcomposer client) spun
forever.

The cause: Debian trixie builds armhf packages with `-D_FILE_OFFSET_BITS=64 -D_TIME_BITS=64` (the
time64 transition). libhybris hands glibc functions to 32-bit bionic code in place of bionic's own,
so bionic's `mmap(..., off_t offset)` landed in glibc's `mmap64`, which reads its 64-bit offset
from a different stack slot, sees garbage, and fails with `EINVAL` before any system call. Bionic
then cannot map `/dev/__properties__/property_info`. The same mismatch hits `clock_gettime`,
`pthread_cond_timedwait`, `fstat`, `localtime` and the other hooks with `off_t`, `time_t` or
`struct timespec` arguments: the Droidian `libhybris-common1` imports 22 such symbols.

The fix is to build libhybris for armhf without those two ABIs:

```sh
# in debian/rules of droidian/libhybris (tested at commit 9cfe3f5)
export DEB_BUILD_MAINT_OPTIONS=hardening=-stackprotectorstrong abi=-lfs,-time64
```

With the rebuilt packages, host `getprop` returns values and the hwcomposer backend starts. arm64
builds are not affected (their `off_t` and `time_t` are already 64-bit). Reported as
[droidian/libhybris#4](https://github.com/droidian/libhybris/issues/4). Until Droidian ships a fix,
build the packages and put them in the image:

```sh
hephaestus/libhybris.sh                     # needs qemu-user-static; writes ~/.cache/pantheon/hephaestus/libhybris
osiris/rootfs.sh --ssh-key ~/.ssh/pantheon_ed25519.pub --device f13 \
  --debs ~/.cache/pantheon/hephaestus/libhybris
```

How it was found, for the next porter: `strace` showed a busy loop on `clock_gettime` right after
`property_info` was opened, checked and closed without an `mmap`. A small program that loads
Android's `libc.so` with `android_dlopen` and calls `__system_properties_init` reproduced it outside
the compositor, where gdb can break on addresses inside bionic (libc base plus the offset of
`PropertyInfoAreaFile::LoadPath`, found with `objdump` on the phone).

## Next

1. Touch (libinput on the touchscreen event device), then charging, audio, Bluetooth, camera.
