---
name: pantheon-port
description: Start a PantheonOS port for a new phone by collecting facts read-only and creating devices/<codename>/. Use when the user wants PantheonOS on a phone that has no device file, or asks whether their phone can run it.
---

# Start a port

Read `docs/porting.md`. Everything in this skill is read-only on the phone.

## 1. Collect facts (read-only)

Run and keep the output:

```sh
adb shell getprop ro.product.model
adb shell getprop ro.product.device
adb shell getprop ro.build.version.release
adb shell getprop ro.vndk.version
adb shell getprop ro.vendor.product.cpu.abilist
adb shell getprop ro.boot.dynamic_partitions
adb shell getprop ro.boot.bootloader
adb shell uname -r
adb shell su -c 'ls /vendor/lib64 >/dev/null 2>&1 && echo has-lib64 || echo no-lib64'
adb shell su -c 'zcat /proc/config.gz | grep -E "CONFIG_(SYSVIPC|IPC_NS|USER_NS|PID_NS|NET_NS|CGROUP_DEVICE|VT|DEVTMPFS)="'
adb shell cat /proc/cpuinfo
isis/backup.sh --dry-run
```

Never run a command that writes to the phone in this skill.

## 2. Judge feasibility and tell the user

- Android 9 or newer with a vendor partition: Halium can work.
- `no-lib64`: vendor is 32-bit only; hardware bridges must be armhf (like the F13).
- Missing kernel options: a custom kernel build is needed (normal for every port).
- `asimddp` missing from `/proc/cpuinfo` (read it from a 64-bit process; a 32-bit shell shows
  different names): llama.cpp's dot-product kernels will not run. Check the CPU revision (MIDR) before
  assuming the kernel hides it; on the F13 the hardware lacks it.
- Under 2 GB of memory: only very small models will run.

## 3. Create the device folder

1. Pick a short codename (the marketing name, lowercase, for example `a13`).
2. Copy `devices/_template/` to `devices/<codename>/`.
3. Fill `device.toml` only with values from step 1. Build the `skip`, `identity` and `bootloader`
   lists from the dry-run partition names; when unsure whether a partition belongs to the
   bootloader chain, put it in `bootloader` (never written) and say so.
4. Write `docs/devices/<codename>.md` following `docs/devices/f13.md`: a facts table with sources,
   the partition summary, kernel sources, and a status table.
5. Run `isis/backup.sh --dry-run` again and check it now matches the new device file.
6. Run `make test` and `make lint`, then help the user open a pull request.
