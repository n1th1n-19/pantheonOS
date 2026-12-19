# Porting PantheonOS to a new phone

Porting means getting the phone's kernel and Android drivers to run under PantheonOS. Shared code
does not change; everything phone-specific goes in `devices/<codename>/`.

## Can your phone run it

You need:

- An unlockable bootloader.
- Android 9 or newer on the stock firmware (Halium needs a Treble vendor partition).
- The phone's kernel source (makers publish it under the GPL).
- 3 GB of memory or more for useful models; 2 GB works for small ones.

## Steps

1. **Collect facts, read-only.** With the phone still on Android and rooted:
   `getprop`, `/proc/cpuinfo`, `/proc/config.gz`, `ls /vendor/lib64`, the partition list
   (`isis/backup.sh --dry-run`), and the stock `boot.img` header (`unpack_bootimg`). The
   `pantheon-port` Claude skill runs these for you.
2. **Create the device folder.** Copy `devices/_template/` to `devices/<codename>/` and fill in
   `device.toml` from those facts. Add `docs/devices/<codename>.md`.
3. **Back up.** Run Isis and verify the backup. Keep it off the phone.
4. **Kernel (Atlas).** Build the phone's kernel with the Halium config fragments, boot it under stock
   Android first, and check it with `mer_verify_kernel_config`.
5. **Halium and Debian.** Follow phases 1b to 3 in [roadmap.md](roadmap.md) for your phone.
6. **Hardware tests.** Asclepius reports which parts work; attach the report to your pull request.

## Rules for the port

- Ask before any command that writes to the phone.
- Never write bootloader partitions.
- One change per boot.
- No vendor blobs or backups in git.
- No phone checks outside `devices/`.

## Sending it

Open a pull request that touches `devices/<codename>/` and `docs/devices/<codename>.md`, with the
Asclepius report and a photo of the phone running PantheonOS.
