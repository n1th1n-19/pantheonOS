#!/usr/bin/env bash
# Hephaestus: builds a 32-bit minimediaservice (droidmedia's camera and media service) from a
# Halium 14 source tree and packages it as pantheon-minimedia32. Phones with a 32-bit-only vendor
# (Galaxy F13) ship only a 32-bit gralloc mapper, so the image's 64-bit service aborts on the first
# camera frame ("gralloc-mapper is missing"). The package holds the service and the 32-bit
# libraries the Halium image lacks, under /usr/lib/pantheon/system32; the phone lays them over the
# container's /system. Feed the .deb to osiris/rootfs.sh --debs. docs/halium.md has the tree setup.
#
# Usage: minimedia32.sh --tree HALIUM_TREE --image ANDROID_ROOTFS_IMG [--out DIR] [--dry-run]
#   --tree   a synced halium-14.0 tree, set up for halium_arm64
#   --image  the android-rootfs.img the phone runs (hephaestus/fetch.sh output)
#   --out    where the .deb goes (default ~/.cache/pantheon/hephaestus/minimedia32)
set -euo pipefail

tree="" image="" out="$HOME/.cache/pantheon/hephaestus/minimedia32" dry_run=0
readelf="${READELF:-readelf}"
version="${MINIMEDIA32_VERSION:-1}"

# droidmedia only builds the service 32-bit up to Android 11; make it 32-bit on every version
patch_android_mk() {
  perl -0pi -e 's/LOCAL_MODULE := minimediaservice\nifeq [^\n]*\nifeq \(\$\(strip \$\(DROIDMEDIA_32\)\), true\)\nLOCAL_32_BIT_ONLY := true\nendif\nendif\n/LOCAL_MODULE := minimediaservice\nLOCAL_MULTILIB := 32\n/' "$1/Android.mk"
  grep -qx 'LOCAL_MULTILIB := 32' "$1/Android.mk" || {
    echo "hephaestus: droidmedia's Android.mk changed; minimediaservice is not 32-bit" >&2
    exit 1
  }
}

needed() { "$readelf" -d "$1" 2>/dev/null | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'; }

# libraries in the image's /system/lib, one name per line
image_libs() {
  if [ -n "${IMAGE_LIBS:-}" ]; then
    cat "$IMAGE_LIBS"
  else
    debugfs -R 'ls -p /system/lib' "$image" 2>/dev/null | awk -F/ '$6 ~ /\.so$/ {print $6}'
  fi
}

# PRODUCT is the build's out/target/product/<name>
package() {
  local product="$1" have todo lib f seen="" stage
  have="$(image_libs)"
  stage="$(mktemp -d)"
  install -D -m 755 "$product/system/bin/minimediaservice" "$stage/data/usr/lib/pantheon/system32/bin/minimediaservice"
  todo="$(needed "$product/system/bin/minimediaservice")"
  while [ -n "$todo" ]; do
    lib="${todo%%$'\n'*}"
    [ "$lib" = "$todo" ] && todo="" || todo="${todo#*$'\n'}"
    case " $seen " in *" $lib "*) continue ;; esac
    seen="$seen $lib"
    grep -qx "$lib" <<<"$have" && continue
    f="$product/system/lib/$lib"
    [ -f "$f" ] || {
      echo "hephaestus: $lib is neither in the image nor in the build" >&2
      exit 1
    }
    install -D -m 644 "$f" "$stage/data/usr/lib/pantheon/system32/lib/$lib"
    todo="$(printf '%s\n%s' "$todo" "$(needed "$f")" | sed '/^$/d')"
  done
  mkdir -p "$stage/control" "$out"
  cat >"$stage/control/control" <<EOF
Package: pantheon-minimedia32
Version: $version
Architecture: armhf
Maintainer: PantheonOS <https://github.com/n1th1n-19/pantheonOS>
Description: 32-bit minimediaservice for phones with a 32-bit-only vendor
 droidmedia's camera service built 32-bit, with the Halium libraries it needs.
EOF
  echo 2.0 >"$stage/debian-binary"
  tar -C "$stage/control" -czf "$stage/control.tar.gz" --owner=0 --group=0 .
  tar -C "$stage/data" -czf "$stage/data.tar.gz" --owner=0 --group=0 .
  deb="$out/pantheon-minimedia32_${version}_armhf.deb"
  rm -f "$deb"
  (cd "$stage" && ar rc "$deb" debian-binary control.tar.gz data.tar.gz)
  rm -rf "$stage"
  echo "hephaestus: $deb"
}

if [ -n "${PANTHEON_PATCH_ONLY:-}" ]; then
  patch_android_mk "$PANTHEON_PATCH_ONLY"
  exit 0
fi

while [ $# -gt 0 ]; do
  case "$1" in
    --tree)
      tree="${2:?--tree needs a folder}"
      shift
      ;;
    --image)
      image="${2:?--image needs a file}"
      shift
      ;;
    --out)
      out="${2:?--out needs a folder}"
      shift
      ;;
    --dry-run) dry_run=1 ;;
    *)
      sed -n '9,12p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
      exit 2
      ;;
  esac
  shift
done
mkdir -p "$out"
out="$(cd "$out" && pwd)"

if [ -n "${PANTHEON_PACKAGE_ONLY:-}" ]; then
  package "$PANTHEON_PACKAGE_ONLY"
  exit 0
fi

[ -f "$tree/build/envsetup.sh" ] || {
  echo "hephaestus: $tree is not a Halium source tree (no build/envsetup.sh)" >&2
  exit 1
}
[ -f "$image" ] || {
  echo "hephaestus: no image at $image (hephaestus/fetch.sh makes it)" >&2
  exit 1
}

# Soong needs far more memory than a 16 GB PC has; cap it so the PC keeps working and give it disk
# swap instead (docs/halium.md). systemd kills only the build if it still runs out.
build=(systemd-run --user --wait --collect --working-directory="$tree"
  -p CPUQuota=680% -p MemoryMax=8500M -p MemorySwapMax=30G -p Nice=19 -p IOSchedulingClass=idle
  -E ALLOW_MISSING_DEPENDENCIES=true
  bash -c 'source build/envsetup.sh && breakfast halium_arm64 && m -j6 minimediaservice')
if [ "$dry_run" = 1 ]; then
  echo "${build[*]}"
  exit 0
fi
patch_android_mk "$tree/vendor/halium/droidmedia"
"${build[@]}"
package "$tree/out/target/product/halium_arm64"
