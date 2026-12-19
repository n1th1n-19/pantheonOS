# Phase 2 plan: Debian with the Halium container boots on the F13

Goal: the phone boots the Atlas kernel into a Debian system, the Halium container starts Android's
hardware services from the stock `vendor` partition, and a PC reaches the phone over SSH on USB.

## Decisions

| # | Decision | Why | Cost if wrong |
|---|---|---|---|
| 1 | Reformat `userdata` as plain ext4 for PantheonOS (owner's choice, 2026-12-20) | Android encrypts the whole partition with a key only Android can unlock (`ro.crypto.metadata.enabled=true`), so Linux cannot share it | Android and the Friday chroot on the phone are erased; Android returns with a factory reset |
| 2 | Root filesystem is **armhf**, with arm64 added as a second architecture for the AI engines | The vendor is 32-bit, so every process that loads vendor libraries must be armhf; Droidian builds and tests this exact layout (armhf rootfs plus arm64) | arm64 services run through multiarch; if that breaks, they get their own arm64 chroot |
| 3 | Droidian (Debian trixie, rolling) packages with `adaptation-hybris-api33`, on the Halium 14 image | Droidian publishes up to API 33; Halium's libhybris loads newer Android libraries in many ports | If libhybris cannot load the API 34 vendor libraries, build libhybris from Halium's `master` branch for API 34 |
| 4 | Boot ramdisk: Droidian's `linux-initramfs-halium-generic` | Already finds `rootfs.img` and `android-rootfs.img` in the root of `userdata` ("halium" file layout) and handles charger mode | Falls back to writing our own init if the F13 needs something it lacks |
| 5 | One flash installs everything: an `odin4` AP archive with `boot.img` (Atlas kernel plus the Halium ramdisk) and a sparse `userdata.img` holding `rootfs.img` and `android-rootfs.img` | Samsung download mode accepts one session per visit; no TWRP or fastboot exists for the F13 | If odin4 cannot flash `userdata`, the fallback is a two-step install from a first boot |
| 6 | First login over SSH on the USB network link, keys only, user `pantheon` with sudo, the owner's public key baked in at build time | No screen UI exists yet; a password login on a network port is not acceptable | Without a working USB link, debug through the kernel's ramoops log after a reboot to Android recovery |

## Tasks (each a pull request, tests first)

1. **`atlas/pack-boot.sh --ramdisk FILE`**: replace the ramdisk as well as the kernel. Test: the
   unpacked image carries the new ramdisk and the stock command line.
2. **`osiris/rootfs/`**: a debos recipe based on Droidian's `droidian_gsi_base.yaml` (armhf,
   `adaptation-hybris-api33`, `openssh-server`, user `pantheon`, the owner's key), built in the
   official debos container. Output: `rootfs.img` (ext4). Test in CI: the recipe renders, and a
   built image contains `/etc/hostname` = `pantheon`, the key, and `adaptation-hybris-api33`.
3. **`osiris/userdata.sh`**: builds an ext4 filesystem the size of the phone's `userdata`
   partition with `rootfs.img` and `android-rootfs.img` in its root, then converts it to a sparse
   image. Test with a small size: the sparse image unpacks to a filesystem that holds both files.
4. **`osiris/install.sh`**: checks every input's hash, prints what will be erased, asks the owner to
   type `wipe`, waits for download mode, flashes `boot.img` and `userdata.img` in one `odin4`
   session, reboots. Tests with the fake `odin4`: refusal without `wipe`, one session, nothing
   flashed when an input is missing.
5. **On the phone (owner present)**: install, then `ssh pantheon@<usb address>`; check
   `lxc-info -n android`, the vendor services (`hwservicemanager`, `vendor.samsung` HALs) and
   `test_hwcomposer`.

## Result (2026-12-20)

PantheonOS boots on the F13. Three problems were found and fixed on the way:

- The bootloader passes `console=ram`, which registers no console, and ignores the boot image's
  command line, so the ramdisk's `run-init` failed with "opening console: No such device". The
  kernel now appends `console=tty0` itself (`CONFIG_CMDLINE_EXTEND`).
- The USB gadget's network interface is `rndis0`, not `usb0`; the link script now reads the name.
- The bootloader only takes an uncompressed kernel; the ramdisk is slimmed and xz-compressed to fit.

| Criterion | State |
|---|---|
| SSH with the owner's key over USB; password refused | passed |
| `lxc-info -n android` shows `RUNNING`; vendor services run | passed (`sys.boot_completed=1`, SDK 34) |
| `test_hwcomposer` draws on the screen | not yet (phase 3) |
| No failed PantheonOS units | `bluebinder`, `lxc-net`, `sensorfwd` fail (phase 3) |

## Pass criteria

- `ssh pantheon@<usb address>` over USB works with the owner's key, and password login is refused.
- `lxc-info -n android` shows `RUNNING`; `hwservicemanager` and the vendor HAL services run.
- `test_hwcomposer` (armhf) draws on the screen.
- `journalctl -b -p err` lists no failures in PantheonOS units.

## Way back to Android

1. Download mode: flash the stock `boot` from the Isis backup with `isis/restore.sh`.
2. Boot into Samsung recovery (Volume Up + Power), choose "Wipe data/factory reset".
3. Android starts as a fresh phone.

## Open questions to settle in task 4

- The PIT file name for `userdata` (read with `odin4 --check-only` in a download-mode visit of its
  own, since a flash cannot follow a check in the same visit).
- Whether the bootloader accepts a `userdata` image that is not encrypted (it should: Android
  formats it at first boot after a wipe).
