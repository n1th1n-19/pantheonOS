#!/bin/sh
# Galaxy F13 setup, run inside the new root filesystem after osiris/rootfs/setup.sh.
# The F13's vendor is 32-bit only. Droidian's API 33 quirk starts vndservicemanager with the 64-bit
# SELinux stub preloaded, which a 32-bit binary cannot load, so the service aborts. Replace that
# init file with one that preloads the 32-bit stub, keeping Droidian's copy as a diversion so
# package upgrades do not put it back.
set -eu
rc=/usr/lib/droid-vendor-overlay/etc/init/vndservicemanager.rc
dpkg-divert --local --rename --divert "$rc.droidian" --add "$rc"
install -m 644 /usr/lib/pantheon/f13/vndservicemanager.rc "$rc"
# The container's /vendor/lib needs a file to bind the stub onto (see the android-mount drop-in).
install -d /usr/lib/droid-vendor-overlay/lib
touch /usr/lib/droid-vendor-overlay/lib/libselinux_stubs.so
# The audio HAL is API 2.0: it routes with set_parameters and has no create_audio_patch, which the
# droid-modern module calls (a NULL pointer). jb2q is the module for these HALs; installing it
# removes droid-modern and the adaptation metapackage that names it, and keeps the rest.
apt-get install -y pulseaudio-modules-droid-jb2q

# the Bluetooth address scripts and the camera wrapper; the overlay copy may lose its mode
chmod 755 /usr/bin/droid/droid-get-bt-address.sh /usr/lib/pantheon/f13/bt-address-prop.sh /usr/bin/pantheon-camera-env
