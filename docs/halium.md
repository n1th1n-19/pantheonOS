# Hephaestus: the Halium system image (phase 1b)

Hephaestus runs Android's hardware services in a container on top of the phone's stock `vendor`
partition. It needs a Halium system image built for the same Android version as the vendor
partition, and for the vendor's CPU mode.

## What the F13 needs

| Requirement | F13 | Choice |
|---|---|---|
| Android version of the vendor partition | 14 (VNDK 34) | Halium 14 (`halium-14.0`); an older system image cannot run on a newer vendor |
| Vendor CPU mode | 32-bit only (`armeabi-v7a`) | the generic `halium_arm` target (Halium also has `halium_arm64`) |
| Kernel | 64-bit Atlas | UBports confirmed in 2025 that a 64-bit kernel with 32-bit Halium works |

No public prebuilt `halium_arm` image for Halium 14 exists, so PantheonOS builds it.

## Build steps

The halium-14.0 manifest has 1,231 projects (a LineageOS 21 tree plus Halium's additions:
libhybris, droidmedia, audioflingerglue, hybris patches).

```sh
mkdir halium-14 && cd halium-14
repo init -u https://github.com/Halium/android -b halium-14.0 --depth=1
repo sync -c --no-tags --no-clone-bundle -j8
./halium/devices/setup halium_arm        # adds device/halium/halium
hybris-patches/apply-patches.sh --mb     # Halium's patches to the Android tree
source build/envsetup.sh
lunch halium_arm-userdebug
mka systemimage
```

The exact `lunch` name and patch script flags are checked against the tree before the first build;
the result is recorded here.

## Disk and time

- A shallow sync of an AOSP-sized tree is reported at about 18 GB (`--depth 1`) to 46 GB (without);
  build output for a system image adds tens of GB. Plan for 150 GB of free space.
- After the backup and the kernel caches, this PC has about 138 GB free, which is not enough
  margin on a work machine. The build waits until the owner picks either an external drive or a
  cleanup.
- Deleting `.repo` after the sync and the darwin and windows prebuilts saves space (the approach
  `halium-ci` uses).
- The build runs at low priority (`nice -n 19`, `ionice -c3`) overnight.

## Order

1. Phase 1 first: flash the Atlas kernel and confirm Android still boots on it. A kernel problem
   found later would cost a Halium rebuild cycle.
2. Then this build.
3. Then phase 2: a Debian root filesystem with the `halium_arm` system image in its container.

## Open questions

- Whether `vndservicemanager` from Halium 14 needs the SELinux status patch documented by the
  stone-ut port on this kernel.
- Whether the audio HAL needs the ABOX firmware built into Atlas (`CONFIG_EXTRA_FIRMWARE`), as on
  the Galaxy A50 port.
