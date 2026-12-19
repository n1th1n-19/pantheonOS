# Atlas: building the kernel

Atlas builds a phone's own kernel source with the options Halium needs, inside a container, from
sources pinned by commit. It can then pack the new kernel into the phone's stock `boot.img`.

## Build

```sh
atlas/build.sh --device f13 --dry-run                     # print every step
atlas/build.sh --device f13 --stock-boot ~/pantheon-backups/<serial>-<date>/boot.img
```

The output lands in `~/.cache/pantheon/atlas/f13/`: `out/arch/arm64/boot/Image` and, with
`--stock-boot`, `boot.img`. You need podman (or docker), git, perl and python3. The first run
downloads about 1.7 GB of kernel source and toolchain.

## What it does

1. Fetches the kernel source at the commit in `devices/<codename>/kernel/kernel.toml`, and the
   Halium config fragments and config checker at the commits in `atlas/sources.lock`.
2. Builds the container from `atlas/Containerfile` (Ubuntu 20.04). Samsung's 4.19 host tools need
   OpenSSL 1.1; on current distributions `scripts/extract-cert` fails to link.
3. Configures: the stock defconfig, then `halium.config`, `droidian.config` and the phone's
   `pantheon.config`, then `olddefconfig`.
4. Runs `mer_verify_kernel_config` and stops on any error.
5. Builds at low CPU priority.
6. With `--stock-boot`, runs `atlas/pack-boot.sh`: same boot header, ramdisk, DTB and command line,
   only the kernel replaced; Samsung's `SEANDROIDENFORCE` magic kept; an unsigned AVB hash footer
   sized to the partition.

## Galaxy F13 notes

- Source: [physwizz/E135-U-s5](https://github.com/physwizz/E135-U-s5) at `0c886ff`, kernel 4.19.198
  (the same version the stock firmware runs), defconfig `exynos850-m13dd_defconfig`, bundled clang
  r383902.
- `pantheon.config` overrides two fragment choices and adds a few options:
  - `SCHED_TUNE` stays on: Samsung's EMS scheduler needs it, and the build fails without it.
  - `USB_CONFIGFS_NCM` stays off: Samsung's modified `f_ncm.c` does not build with `-Werror`.
    The USB network link uses RNDIS from the Halium fragment.
  - `STATIC_USERMODEHELPER` off and `L2TP` on, so `mer_verify_kernel_config` reports no errors.
  - `LOCALVERSION="-atlas"`, `ZRAM` and LZ4.
- The config check passes with 0 errors and 49 warnings (optional features).
- The stock `boot.img` (header v2, 44 MiB partition) repacks byte-identically with the stock kernel,
  which confirms the packing is correct.
- The F13's boot partition is not verified at boot on this unlocked phone: the Magisk-patched boot
  runs even though its AVB footer still carries Samsung's signature over the original contents.
- The CPU has no dot-product instructions (Cortex-A55 r0p1), so no kernel option can add them.

## Testing a new kernel on the phone

Done for the F13 on 2026-12-20: the phone booted `4.19.198-atlas+` with Magisk root, Wi-Fi, audio
output and the Friday stack working, and `/proc/config.gz` shows the Halium options. Always have the
phone in hand for this test: a kernel that does not boot can only be recovered with the buttons.

1. Verify the Isis backup: `isis/verify.sh <backup>`.
2. Reboot to download mode: `adb reboot download`.
3. Flash Atlas: `atlas/flash.sh ~/.cache/pantheon/atlas/f13/boot.img`. It prints the `odin4`
   command and the way back, and flashes only after you type `boot`.
4. Pass: Android and Magisk root come back, `uname -r` ends in `-atlas`, Wi-Fi, sound and the
   Friday app still work.
5. Fail (boot loop or black screen): hold Volume Down + Power to force a restart, then Volume Up +
   Volume Down while plugging USB to enter download mode, and flash the stock `boot.img` back with
   `isis/restore.sh <backup> boot`.
