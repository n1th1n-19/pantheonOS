# Flashing Samsung phones from Linux

PantheonOS flashes Samsung phones with [`odin4`](https://github.com/Llucs/odin4), an open-source
(Apache-2.0) tool that speaks Samsung's download-mode protocol. `heimdall` is a fallback; many
users report "Protocol initialisation failed" with it on recent Samsung phones.

## Getting odin4

Build it from source (tag `v7.3.1` was used for PantheonOS). Without Qt, only the command-line tool:

```sh
git clone --depth 1 -b v7.3.1 https://github.com/Llucs/odin4 && cd odin4
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DODIN4_BUILD_GUI=OFF
cmake --build build && cp build/odin4 ~/.local/bin/
```

It needs `cmake`, `ninja`, `g++`, `libusb-1.0` development files and Crypto++. If your
distribution lacks them, build inside an `ubuntu:24.04` container with
`apt-get install cmake ninja-build g++ pkg-config libusb-1.0-0-dev libcrypto++-dev`; the binary only
needs `libusb-1.0` at run time.

To use it without root, install its udev rule once (needs sudo), then unplug and replug the phone:

```sh
sudo cp udev/60-odin4.rules /etc/udev/rules.d/ && sudo udevadm control --reload-rules
```

Without the rule, odin4 reports `LIBUSB_ERROR_ACCESS`.

`odin4 -l` lists phones in download mode. Isis and Atlas wait up to 60 seconds for the phone to
appear, then flash in a single odin4 session with `--reboot`. odin4 matches every file in the archive
against the phone's partition table before writing. Do not run `odin4 --check-only` right before a
flash: Samsung download mode accepts one session per visit, and on the F13 the flash that followed a
check failed its handshake (nothing was written; restarting into download mode clears it).

## Download mode on the Galaxy F13

1. Power the phone off.
2. Hold Volume Up and Volume Down together.
3. Plug in the USB cable while holding them.
4. Press Volume Up on the warning screen.

From a running phone with adb: `adb reboot download`.

## What PantheonOS writes, and what it never writes

| Partition | Written by | When |
|---|---|---|
| `boot` | Atlas, Isis restore | phase 1 onward, after asking |
| `vbmeta` | Atlas | phase 1, once, with verification disabled, after asking |
| `userdata` | Osiris | phase 2 onward, after asking |
| `recovery` | Persephone | phase 6, after asking |
| `up_param` (boot logo) | Eos logo gate | optional, last, with a verified backup |
| Bootloader chain (`bota`, `ldfw`, `tzsw`, `tzar`, `keystorage`, `uh`, `uhcfg`, `blcmd`, `steady`, `param`, `mmcblk0boot*`) | nobody | never |
| Identity (`efs`, `sec_efs`, `cpefs`, `keydata`, `keyrefuge`) | Isis restore with `--allow-identity` | only to restore the same phone's own backup |

## Images and AP files

`odin4` takes tar files. Isis builds one with a single `<partition>.img` inside and passes it with
`-a`. Run `odin4 -l` to confirm the phone is seen before the first flash.

## If the phone will not boot after a flash

1. Enter download mode (steps above).
2. Flash the partition you changed back from your Isis backup with `isis/restore.sh`.
3. If download mode itself does not appear, stop and ask for help in an issue. Do not try other
   tools on the bootloader.
