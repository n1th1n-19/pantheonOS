#!/bin/sh
# Runs inside the new root filesystem (debos chroot). Sets the hostname, creates the pantheon user
# with the owner's SSH key and no password, and enables the PantheonOS units.
# Usage: setup.sh HOSTNAME   (expects the owner's public key at /root/pantheon-key/authorized_keys)
set -eu
hostname="$1"

echo "$hostname" >/etc/hostname
printf '127.0.0.1\tlocalhost\n127.0.1.1\t%s\n' "$hostname" >/etc/hosts

useradd --create-home --shell /bin/bash --groups sudo,audio,video pantheon
# Start the owner's user services (the sound server among them) at boot, with nobody logged in.
mkdir -p /var/lib/systemd/linger && touch /var/lib/systemd/linger/pantheon
passwd --lock pantheon
install -d -m 700 -o pantheon -g pantheon /home/pantheon/.ssh
install -m 600 -o pantheon -g pantheon /root/pantheon-key/authorized_keys /home/pantheon/.ssh/authorized_keys
rm -rf /root/pantheon-key
# The account has no password, so sudo cannot ask for one; access is guarded by the SSH key.
echo 'pantheon ALL=(ALL) NOPASSWD:ALL' >/etc/sudoers.d/pantheon
chmod 440 /etc/sudoers.d/pantheon

chmod 755 /usr/lib/pantheon/usb-net.sh /usr/lib/pantheon/apex-mount.sh /usr/lib/pantheon/charge-limit.sh /usr/lib/pantheon/wait-hwcomposer.sh /usr/lib/pantheon/wait-wayland.sh /usr/lib/pantheon/hand-over.sh
chmod 755 /usr/lib/pantheon/asclepius/*.sh
ln -sf /usr/lib/pantheon/asclepius/asclepius.sh /usr/bin/asclepius
systemctl enable ssh pantheon-usb-net.service pantheon-apex.service pantheon-charge-limit.service pantheon-athena.service pantheon-hermes.service pantheon-apis.service pantheon-phoc.service pantheon-eos.service pantheon-ra.service pantheon-touch-boost.service
systemctl --global enable pantheon-thoth.service pantheon-gaia.service
systemctl enable lxc@android.service 2>/dev/null || true
# lxc-net builds a bridge for container networking; the Android container shares the host's
# network (lxc.net.0.type = none), and Halium kernels often lack bridges, so it only fails
systemctl mask lxc-net.service
# arm64 libraries for the AI engines next to the armhf base
dpkg --add-architecture arm64
