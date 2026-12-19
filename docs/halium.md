# Hephaestus: the Halium system image (phase 1b)

Hephaestus runs Android's hardware services in a container on top of the phone's stock `vendor`
partition. The container boots a Halium system image built for the same Android version as the
vendor partition.

## What the F13 needs

| Requirement | F13 | Choice |
|---|---|---|
| Android version of the vendor partition | 14 (VNDK 34) | Halium 14; an older system image cannot run on a newer vendor |
| Vendor CPU mode | 32-bit only (`armeabi-v7a`) | a system image that carries 32-bit libraries |
| Kernel | 64-bit Atlas | 64-bit system services, 32-bit vendor services side by side |

## The prebuilt image is enough

UBports' CI builds a generic Halium 14 image for `halium_arm64`. It is multilib: besides
`/system/lib64` it carries `/system/lib` with 414 32-bit libraries, and its `build.prop` lists
`ro.system.product.cpu.abilist32=armeabi-v7a` (SDK 34, `lineage_halium_arm64-userdebug 14
AP2A.240905.003`). The F13's 32-bit vendor services and the armhf bridge processes find their
system libraries there. No local Halium build is needed.

```sh
hephaestus/fetch.sh halium-14-arm64 ~/.cache/pantheon/hephaestus
```

This downloads the image pinned in `hephaestus/halium.lock` (UBports CI build 634, 144,313,160
bytes, SHA-256 checked) and extracts `android-rootfs.img` (453,488,640 bytes, ext4).

Halium's generic 32-bit target (`halium_arm`) has no Halium 14 device tree: the `halium-14.0`
manifest points at a branch of `android_device_halium_halium` that does not exist. The arm64 image
with 32-bit support is the supported path.

## Building it from source instead (fallback)

Only if the prebuilt image turns out to lack something the F13 needs. Plan for about 150 GB of disk
and several hours.

```sh
repo init -u https://github.com/Halium/android -b halium-14.0 --depth=1
repo sync -c --no-tags --no-clone-bundle -j8
./halium/devices/setup halium_arm64
hybris-patches/apply-patches.sh --mb
source build/envsetup.sh && breakfast halium_arm64
mka rawsystemimage          # out/target/product/halium_arm64/android-rootfs.img
```

UBports builds it with `haliumDeviceBuild('14.0', 'halium_arm64', 'lineage_halium_arm64-ap2a', ...)`
in `gitlab.com/ubports/community-ports/jenkins-ci/generic_arm64` (branch `halium-14.0`).

## Next (phase 2)

A Debian root filesystem with this image in its LXC container, the Atlas kernel, and the stock
vendor partition.

## Open questions

- Whether `vndservicemanager` from this image needs the SELinux status patch documented by the
  stone-ut port on this kernel.
- Whether the audio HAL needs the ABOX firmware built into Atlas (`CONFIG_EXTRA_FIRMWARE`), as on
  the Galaxy A50 port.
