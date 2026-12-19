# Phase 0: back up the phone

Isis copies every partition of a rooted Android phone to your computer and proves each copy matches
the phone. Do this before anything is flashed. On the Galaxy F13 the backup is the only way back to
stock: its bootloader cannot take older firmware, and stock firmware for build `E135FXXSEEZE2` is
not published.

## What you need

- The phone rooted with Magisk, USB debugging on, and `adb` authorised for this computer.
- About 8 GB free on the computer for an F13 (Isis checks for the total plus 10 %).
- This repository: `git clone https://github.com/n1th1n-19/pantheonOS`.

## 1. See what will be copied (reads only)

```sh
isis/backup.sh --dry-run
```

Isis matches your phone's model to a file in `devices/` and lists every partition with its size.
Partitions marked `skip` are not copied: `userdata` (your Android data, tens of GB and encrypted by
Android) and whole-disk aliases. If no device file matches, Isis says so and uses the generic lists
from `devices/_template/device.toml`.

## 2. Make the backup

```sh
isis/backup.sh                 # to ~/pantheon-backups/<serial>-<date>/
isis/backup.sh --with-data     # also /data/debian and /data/adb as data.tar
isis/backup.sh --out /mnt/usb  # another folder; never inside this repository
```

For each partition Isis hashes it on the phone, copies it, hashes the copy, and stops if the two
differ. The folder gets:

- `<partition>.img` for every partition
- `SHA256SUMS`, the hashes
- `manifest.json`: phone model, serial, build, bootloader version, device file, sizes

The folder is created with mode `700`. It contains your IMEI and device keys: keep it on your own
disks, never upload it, never commit it. The repository's `.gitignore` and CI block image files.

## 3. Check it, now and later

```sh
isis/verify.sh ~/pantheon-backups/<serial>-<date>
```

Run this after copying the backup anywhere else, and before any restore.

## Restoring one partition

```sh
isis/restore.sh ~/pantheon-backups/<serial>-<date> boot --dry-run   # show the command only
isis/restore.sh ~/pantheon-backups/<serial>-<date> boot
```

Isis checks the image hash, packs it as an `odin4` AP file, prints the exact command, and flashes
only after you type the partition name. Put the phone in download mode first: see
[flashing.md](flashing.md).

Isis refuses:

- bootloader partitions, always (a bad write there cannot be undone on these phones);
- identity partitions (`efs`, `sec_efs`, `cpefs`, key stores) unless you pass `--allow-identity`,
  and you should only ever restore those onto the same phone they came from.

## Get stock firmware too, if it exists

Check [samfw.com/firmware/SM-E135F](https://samfw.com/firmware/SM-E135F) or a downloader such as
`samloader` for a build with the same or newer bootloader number as yours (the fifth character from
the end of the build name; for `E135FXXSEEZE2` it is `E`). Older bootloaders will not flash. If none
exists yet, your Isis backup is your recovery plan.
