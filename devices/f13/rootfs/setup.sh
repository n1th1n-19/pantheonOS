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
