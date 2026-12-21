# Installing PantheonOS

PantheonOS does not install on any phone yet. Today you can only back up a phone with Isis, which is
the first step of every install. See [phase-0-backup.md](phase-0-backup.md).

## Before you try it later

- Installing replaces Android on the phone. Your Android data will be gone.
- It needs an unlocked bootloader and root. Unlocking erases the phone and, on Samsung, permanently
  trips Knox.
- A wrong flash can leave the phone unable to boot. Only follow the steps for your exact model.
- Supported phones are listed in [roadmap.md](roadmap.md) and under [devices/](devices/).

The full install guide arrives with phase 6.

## Updating an installed phone without flashing

The system lives in `/userdata/rootfs.img`, a file on the userdata partition. A new image can
replace that file over SSH, which keeps the models, Android's data and the old system, and writes
no partition. Done on the F13 on 2026-12-21 over the USB link:

```sh
# on the PC: build the image (docs/phase-4.md, The image), then copy it and check the hash
gzip -1 -c rootfs.img | ssh pantheon@172.16.42.1 'gunzip | sudo tee /userdata/rootfs.img.new >/dev/null'
sha256sum rootfs.img; ssh pantheon@172.16.42.1 sha256sum /userdata/rootfs.img.new

# on the phone: carry over what the image does not have (Wi-Fi, SSH host keys, Hermes tokens,
# Metis's thread count, Thoth's token)
sudo mkdir -p /mnt/newroot && sudo mount -o loop /userdata/rootfs.img.new /mnt/newroot
sudo cp -a /etc/NetworkManager/system-connections/. /mnt/newroot/etc/NetworkManager/system-connections/
sudo cp -a /etc/ssh/ssh_host_* /mnt/newroot/etc/ssh/
sudo cp -a /etc/pantheon/hermes-tokens /etc/pantheon/athena.conf /mnt/newroot/etc/pantheon/
sudo install -d -m 700 -o pantheon -g pantheon /mnt/newroot/home/pantheon/.config /mnt/newroot/home/pantheon/.config/pantheon
sudo cp -a /home/pantheon/.config/pantheon/hermes-token /mnt/newroot/home/pantheon/.config/pantheon/
sudo umount /mnt/newroot

# swap and reboot; the old system stays as rootfs.img.old
sudo mv /userdata/rootfs.img /userdata/rootfs.img.old
sudo mv /userdata/rootfs.img.new /userdata/rootfs.img
sudo systemctl reboot
```

The copy took about 2 minutes, over USB and over Wi-Fi alike. After the reboot, run `asclepius` as
the pantheon user, not with sudo: the audio test needs that user's PulseAudio.

To go back, swap `rootfs.img.old` in the same way. That needs SSH: a new image that does not boot
far enough to start SSH can only be fixed by flashing in download mode (`osiris/install.sh`), which
erases userdata. Check the new image before the swap, at least for the SSH key and the services
that bring up SSH and the USB link:

```sh
debugfs -R 'cat /home/pantheon/.ssh/authorized_keys' rootfs.img
debugfs -R 'stat /etc/systemd/system/multi-user.target.wants/pantheon-usb-net.service' rootfs.img
```
