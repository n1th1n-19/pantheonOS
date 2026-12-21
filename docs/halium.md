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

## The 32-bit camera service (32-bit vendors)

The prebuilt image's `minimediaservice` is 64-bit, and a 32-bit vendor has only a 32-bit gralloc
mapper, so the camera needs the service rebuilt 32-bit (`docs/phase-3.md`, Camera).
`hephaestus/minimedia32.sh` does the build and the packaging; the tree comes first:

```sh
repo init -u https://github.com/Halium/android -b halium-14.0 --depth=1 --no-clone-bundle
# optional: a .repo/local_manifests file with <remove-project path=.../> for cts, developers/*,
# device/generic/goldfish*, device/google/cuttlefish*, kernel/prebuilts/*, emulator and darwin
# prebuilts, which the service does not need
repo sync -c -j8 --no-tags --no-clone-bundle --optimized-fetch
./halium/devices/setup halium_arm64
hybris-patches/apply-patches.sh --mb
hephaestus/minimedia32.sh --tree ~/halium --image ~/.cache/pantheon/hephaestus/halium-14-arm64/android-rootfs.img
```

What it took on a PC with 16 GB of RAM and 8 cores (December 2026):

- **Disk.** The trimmed sync is 99 GB; the build adds about 17 GB.
- **Memory.** Soong's analysis of the whole tree needs about 26 GB (8.5 GB of RAM plus about 17 GB of
  swap at its peak). The script caps the build at 8.5 GB of RAM and 6.8 cores so the PC stays
  usable; add disk swap first (`/home` on btrfs:
  `sudo btrfs filesystem mkswapfile --size 16g FILE && sudo swapon -p 200 FILE`, twice). The
  analysis took about 20 minutes on swap, the compile 17 minutes.
- **A trimmed tree breaks three things.** Without `kernel/prebuilts`, Soong panics on
  `microdroid_gki-android14-6.1_kernel_signed`: move `packages/modules/Virtualization` out of the
  tree. Without `cts`, Kati stops on `CtsBionicRootTestCases`: move `test/cts-root` out, and in
  `build/make/core/definitions.mk` turn the `cannot copy target from multiple modules` error into a
  warning. `test/` and `hardware/google` must stay: other projects use their module types and
  namespaces.

The result is `pantheon-minimedia32_1_armhf.deb`: the service plus the 14 libraries the image lacks
(camera HIDL interfaces, `libexif`, `libyuv`, `media_permission-aidl-cpp`). The libraries are built
from the current `halium-14.0` branch, not the exact sources of the pinned image; they run against
the image's own `libgui`, `libui` and `libbinder` on the F13.

## Next (phase 2)

A Debian root filesystem with this image in its LXC container, the Atlas kernel, and the stock
vendor partition.

## Open questions

- Whether `vndservicemanager` from this image needs the SELinux status patch documented by the
  stone-ut port on this kernel.
- Whether the audio HAL needs the ABOX firmware built into Atlas (`CONFIG_EXTRA_FIRMWARE`), as on
  the Galaxy A50 port.
