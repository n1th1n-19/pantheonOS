#!/usr/bin/env bash
# Runs inside the armhf container started by hephaestus/libhybris.sh: adds the Droidian archive (for
# android-headers-30 and glibc-downgrade), builds libhybris at the pinned commit without the 64-bit
# off_t/time_t ABI and copies the .deb files to /out.
# Usage: libhybris-build.sh SOURCE_URL COMMIT
# PANTHEON_PATCH_ONLY=DIR only patches DIR/debian/rules (tests).
set -euo pipefail

patch_rules() {
  local rules="$1/debian/rules" line='export DEB_BUILD_MAINT_OPTIONS=hardening=-stackprotectorstrong'
  grep -qx "$line" "$rules" || {
    echo "libhybris-build: $rules no longer has '$line'; update the patch" >&2
    exit 1
  }
  sed -i "s/^$line\$/$line abi=-lfs,-time64/" "$rules"
}

if [ -n "${PANTHEON_PATCH_ONLY:-}" ]; then
  patch_rules "$PANTHEON_PATCH_ONLY"
  exit 0
fi

src="${1:?source URL}" commit="${2:?commit}"
export DEBIAN_FRONTEND=noninteractive
echo "deb [signed-by=/droidian.gpg] http://releases.droidian.org/snapshots/current rolling main" \
  >/etc/apt/sources.list.d/droidian.list
apt-get update
apt-get install -y --no-install-recommends ca-certificates git devscripts equivs build-essential
git clone --filter=blob:none "$src" /src
git -C /src checkout --detach "$commit"
patch_rules /src
cd /src
mk-build-deps --install --remove --tool 'apt-get -y --no-install-recommends' debian/control
dpkg-buildpackage -b -us -uc
cp ../*.deb /out/
