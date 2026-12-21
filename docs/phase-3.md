# Phase 3: hardware on the F13

Phase 2 left a booting Debian with the Halium container and SSH over USB. Phase 3 brings up the
phone's parts one at a time: display, touch, charging, Wi-Fi, audio, microphone, Bluetooth, camera.

## Status (2026-12-20)

| Part | State | Notes |
|---|---|---|
| Wi-Fi | works | needs `wpasupplicant`; connect on `wlan0` explicitly (`nmcli device wifi connect SSID ifname wlan0`), the phone also has `swlan0` and `p2p0` |
| Display | works | `phoc` on the wlroots hwcomposer backend drives the 1080x2408 panel at 60 Hz (GLES 3.2 on the Mali-G52); `weston-simple-shm` shows its pattern on the screen |
| Touch | works with a kernel patch | Himax HX83112F on `/dev/input/event5`; libinput in `phoc` picks it up. See below |
| Charging | works, capped at 80 % | the kernel charges on its own over USB; `pantheon-charge-limit.service` sets the cap at boot. See below |
| Audio and microphone | work | PulseAudio with the droid module on the vendor audio HAL; tested by playing a tone on the speaker and finding it in the microphone recording. See below |
| Bluetooth | works with a kernel patch | `bluebinder` passes HCI from the vendor HAL to BlueZ; the controller has the phone's own address and a scan found a PC at -47 dBm. See below |
| Camera | works | front and back cameras give frames through GStreamer's `droidcamsrc`, with a 32-bit `minimediaservice`; the owner runs clients through `pantheon-camera-env`. See below |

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

### Touch firmware is lost at every panel power-on

The F13's Himax HX83112F is one chip for the display and the touch panel, and it has no flash: the
driver loads the touch firmware into it at boot. Turning the panel on resets the chip, which wipes
that firmware. After that the driver logs only `All Zero event` and `point data_checksum not match`
and sends no touch events.

On Android, the system writes the display state to `/sys/class/sec/tsp/enabled` at every screen
on and off, and the driver reloads the firmware on resume. Writing the same states by hand after
the compositor started brought touch back:

```sh
for v in 1,0 1,1 2,0 2,1; do echo $v | sudo tee /sys/class/sec/tsp/enabled; done
```

The values are `display_state,display_event` from the driver: state 1 is off and 2 is on, event 0
is early and 1 is late. The first power-on after boot finds the driver resumed, so it has to be
suspended (state 1) before the resume reloads anything.

`devices/f13/kernel/patches/0001-himax-reload-touch-firmware-on-unblank.patch` does this in the
kernel: the driver follows the framebuffer blank events, so touch comes back after every panel
power-on with any compositor. Atlas applies a phone's `kernel/patches/*.patch` in name order.

### Charging and the charge cap

Samsung's battery driver charges over USB with nothing from userspace. A phone that stays plugged
in would sit at 100 %, so Thor caps it: `pantheon-charge-limit.service` runs
`/usr/lib/pantheon/charge-limit.sh` at every boot, because the kernel forgets the cap at reboot.
It reads `LIMIT` (default 80) and `KNOB` from `/etc/pantheon/charge-limit.conf`; without `KNOB`
it writes the standard `charge_control_end_threshold`.

The F13's overlay sets `KNOB` to `/sys/class/power_supply/battery/batt_full_capacity`, the knob
behind One UI's "protect battery". At the limit the driver stops charging and USB keeps powering
the phone; charging starts again 2 % below the limit. Writing `80 HIGHSOC` instead would turn off
the charger input and run the phone from the battery.

Holding the power key powers the phone off, and Samsung's kernel turns that into a reboot while USB
is connected (`sec_power_off: charger connected or power off failed(0), reboot!`). Charging with
the phone off needs Samsung's charger mode in the boot image (Eos and Thor, later).

### Audio: three fixes between PulseAudio and the vendor HAL

PulseAudio loads the vendor audio HAL (`audio.primary.exynos850.so`) through libhybris with the
droid module. It took three fixes:

1. **Samsung's extended VNDK libraries.** The HAL needs `get_dai_link` and `mixer_read_event_sec`,
   which only Samsung's copies of `libaudioroute` and `libtinyalsa` in `/vendor/lib/vndk` define.
   Android's linker config puts that folder first for vendor code; libhybris searches only
   `HYBRIS_LD_LIBRARY_PATH`, so the F13 sets it for the PulseAudio user service
   (`/etc/systemd/user/pulseaudio.service.d/20-pantheon-vendor-vndk.conf`).
2. **The `audio` group.** The HAL opens `/dev/snd/controlC0`, which only `root` and `audio` may
   open, so the owner account joins `audio`.
3. **The droid module for API 2.0.** The HAL reports API 2.0 and routes with `set_parameters`.
   `pulseaudio-modules-droid-modern` routes with audio patches (API 3.0+) and called the HAL's
   NULL `create_audio_patch`; `pulseaudio-modules-droid-jb2q` is the module for these HALs.

The owner account lingers, so its user services, PulseAudio among them, start at boot with nobody
logged in.

Testing without listening: play a 1 kHz tone on `sink.primary-out` while `parec` records
`source.droid`, then compare the 1 kHz energy (Goertzel) with a recording made in silence. After a
reboot it was 5504 with the tone and 0.5 without; 700 Hz and 1500 Hz stayed below 1.

### Bluetooth: Samsung's HCI sockets and three start-up races

Samsung's defconfig leaves the Linux Bluetooth stack off. With `CONFIG_BT=y` the phone booted and
then reset about 45 s later, at every boot, because the first program to open an HCI socket
crashed the kernel. Samsung commented out most of `net/bluetooth/hci_sock.c`: its
`hci_sock_create` returns 0 without a socket, and `bt_sock_create` then hits `BUG_ON(!sk)`. The
rest of `net/bluetooth` matches Linux 4.19.198.
`devices/f13/kernel/patches/0002-bluetooth-restore-upstream-hci-sock.patch` restores the upstream
file. Samsung's crash record named the line: after a reset, `/proc/reset_reason_extra_info` holds
`"BUG":"net/bluetooth/af_bluetooth.c:71"` and the call stack.

To find it without a serial console: mask `bluebinder` and `bluetooth` so the phone stays up,
start `bluebinder` by hand, and read `/proc/reset_reason_extra_info` after the reset.
`/proc/last_kmsg` holds only the bootloader's log, and a forced restart overwrites the reason.

Then three start-up races:

1. `waitforservice` and `bluebinder` load Android's libc through libhybris, so `bluebinder` now
   starts after `pantheon-apex.service` (shared, for every phone).
2. Droidian's `waitforservice` pattern matches `wlbtd`, which runs several seconds before the
   Bluetooth HAL, so `bluebinder` could not reach the HAL and hit systemd's restart limit.
3. At its first HCI open the HAL cannot read the address in efs (`ro.bt.bdaddr_path`) and makes
   up a random one, different at every boot.

`pantheon-bt-address.service` fixes both of the last two: it waits for
`init.svc.vendor.bluetooth-1-0`, then sets `persist.service.bdroid.bdaddr` from
`/mnt/vendor/efs/bluetooth/bt_addr`. It is a unit of its own because `bluebinder`'s
`DevicePolicy=strict` blocks `lxc-attach` even with `ExecStartPre=+`. Droidian's
`bluebinder_post.sh` also needs the address and calls the F13's `droid-get-bt-address.sh`.

### Camera: a 32-bit camera service

GStreamer's `droidcamsrc` (`gstreamer1.0-droid`, armhf) talks to droidmedia's `minimediaservice`
in the container, which hosts Android's camera service and talks to Samsung's camera HAL. Three
things stood in the way:

1. **The library path.** The armhf process loaded the 64-bit `libicuuc.so` from an APEX and the
   vendor's `libcodec2_vndk.so`, whose `GraphicBufferMapper::lock` has an older signature. The
   working `HYBRIS_LD_LIBRARY_PATH` lists Android's 32-bit runtime first and `/system/lib` before
   `/vendor/lib`:
   `/android/apex/com.android.i18n/lib:/android/apex/com.android.runtime/lib/bionic:/system/lib:/vendor/lib/vndk:/vendor/lib:/odm/lib`.
2. **The preview pipeline.** `droidcamsrc` builds its preview from `appsrc`, `videoconvert` and
   `appsink`. Without `gstreamer1.0-plugins-base` it fails silently before PAUSED; the recipe now
   installs base, good (`jpegenc`) and the tools.
3. **A 32-bit gralloc mapper.** The camera opened, then the image's 64-bit `minimediaservice`
   aborted on the first frame: `gralloc-mapper is missing`. The F13's vendor ships only
   `/vendor/lib/hw/android.hardware.graphics.mapper@4.0-impl.so`, and only a 32-bit process can
   load it. droidmedia builds the service 32-bit only up to Android 11.
   `hephaestus/minimedia32.sh` builds it 32-bit from a Halium 14 tree and packages it with the 14
   libraries the image lacks (`pantheon-minimedia32`, in `/usr/lib/pantheon/system32`). The F13's
   `android-mount` drop-in lays them over the container's `/system` with read-only overlays
   (`30-pantheon-minimedia32.conf`). Without the package the mounts fail and the container keeps
   the 64-bit service.

Checked on the phone after a cold boot: the back camera (0) and the front camera (1) both saved
JPEGs, about 8 frames a second into `jpegenc`. Frames come out in the sensor's orientation (90°).

Camera clients run as the owner. The owner is in `video`, which a udev rule gives `/dev/hwbinder`
(without it droidmedia aborts while GStreamer scans the plugin, and GStreamer then blacklists
`droidcamsrc` in `~/.cache/gstreamer-1.0`) and `/dev/ion` (without it the client crashes mapping the
first frame). The container has its own `/dev`, so Android's services are unaffected; any member of
`video` can reach every hardware service over hwbinder, and only the owner is one.
`pantheon-camera-env` sets the library path above for one command, because the display stack loads
the vendor EGL with the default path:

```sh
pantheon-camera-env gst-launch-1.0 -e droidcamsrc camera-device=0 \
  ! video/x-raw,format=NV21 ! videoconvert ! jpegenc ! multifilesink location=/tmp/cam%03d.jpg
```

Horus takes upright photos on top of this ([horus.md](horus.md)). Still open: full-resolution stills
through `droidcamsrc`'s image pad.

### Asclepius: one test per part

The phase ends when one test per part passes on the phone and idle memory is measured.
`asclepius` runs those tests; see [asclepius.md](asclepius.md). On 2026-12-21 all eight parts
passed on the F13 and idle memory was 585 MiB used, 3107 MiB available; the breakdown is in
[ram-budget.md](ram-budget.md).

While idle, the load average sits near 11 with the CPUs 95 % idle. Samsung's TrustZone driver
threads (`tz_worker_thread` and others) wait in uninterruptible sleep, which Linux counts as load.
They use no CPU.

## Next

1. Horus vision, after Athena (phase 4); the camera service is in [horus.md](horus.md).
