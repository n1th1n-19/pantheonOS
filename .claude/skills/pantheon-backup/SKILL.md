---
name: pantheon-backup
description: Back up an Android phone's partitions with PantheonOS Isis before any flashing. Use when the user wants to back up a phone, prepare a phone for PantheonOS, check an existing backup, or restore one partition.
---

# Back up a phone with Isis

Isis lives in `isis/` in the PantheonOS repository. Read `docs/phase-0-backup.md` first.

## Steps

1. Check the phone is connected and rooted (read-only):
   `adb get-state`, `adb shell su -c id`. If either fails, tell the user how to enable USB debugging
   and approve root for the shell in Magisk. Stop until it works.
2. Run the dry run and show the user the output:
   `isis/backup.sh --dry-run`
   Point out which device file was matched. If it says `_template`, the phone has no device file:
   offer the `pantheon-port` skill after the backup.
3. Confirm the output folder with the user. The default is `~/pantheon-backups/`. Never use a folder
   inside the repository; Isis refuses it anyway.
4. Run the backup: `isis/backup.sh` (add `--with-data` if the user wants `/data/debian` and
   `/data/adb`). It reads only; no confirmation is needed for reading.
5. Verify it: `isis/verify.sh <folder>`. Report the number of files and the total size.
6. Remind the user, in plain words, that the folder holds their IMEI and device keys: keep a second
   copy on another disk, never upload it, never commit it.

## Restoring

- Always run `isis/restore.sh <folder> <partition> --dry-run` first and show the command.
- Before the real restore, ask the user to put the phone in download mode and to confirm. Isis then
  asks them to type the partition name; let them type it themselves.
- Never restore bootloader partitions (Isis refuses). Restore identity partitions only with
  `--allow-identity`, only onto the same phone, and only when the user asks for it explicitly.
