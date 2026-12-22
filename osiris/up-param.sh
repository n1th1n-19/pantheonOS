#!/usr/bin/env bash
# Osiris up_param: builds the bootloader images for Samsung phones from a verified Isis backup.
# logo.jpg becomes Eos's first frame and booting_warning.jpg becomes black, both at their original
# size; every other file is kept byte for byte. Writes AP_up_param.tar and a rollback tar holding the
# backup. Never flashes: it prints the odin4 commands. up_param is a bootloader partition; see
# docs/eos.md before flashing.
#
# Usage: up-param.sh BACKUP_DIR [--out DIR]
#   BACKUP_DIR  an Isis backup with up_param.img and SHA256SUMS
#   --out       where the tars go (default ~/.cache/pantheon/osiris/up_param)
# Needs eos (cargo build --release -p eos; or set PANTHEON_EOS) and ImageMagick.
set -euo pipefail

die() {
  echo "up-param: $*" >&2
  exit 1
}

backup="" out="$HOME/.cache/pantheon/osiris/up_param"
eos="${PANTHEON_EOS:-eos}"
while [ $# -gt 0 ]; do
  case "$1" in
    --out)
      out="${2:?--out needs a folder}"
      shift
      ;;
    -*)
      sed -n '9,12p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
      exit 2
      ;;
    *) backup="$1" ;;
  esac
  shift
done
[ -n "$backup" ] || {
  sed -n '9,12p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
  exit 2
}

img="$backup/up_param.img"
[ -f "$img" ] || die "$backup has no up_param.img"
grep -E '  up_param\.img$' "$backup/SHA256SUMS" | (cd "$backup" && sha256sum -c --quiet -) ||
  die "up_param.img does not match its recorded hash; not building from it"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/files"
tar -xf "$img" -C "$work/files"
tar -tf "$img" >"$work/order"
for f in logo.jpg booting_warning.jpg; do
  grep -qx "$f" "$work/order" || die "up_param.img has no $f; this phone's bootloader images differ"
done

# ImageMagick 6 (Debian, Ubuntu) has convert and identify instead of magick
if ! command -v magick >/dev/null; then
  magick() { if [ "$1" = identify ]; then identify "${@:2}"; else convert "$@"; fi; }
fi

size() { magick identify -format '%w %h\n' "$1"; }
# Baseline JPEG, no metadata: the bootloader's decoder is simple.
jpeg=(-strip -interlace none -type TrueColor -quality 100 -sampling-factor 1x1)

read -r w h < <(size "$work/files/logo.jpg")
"$eos" still "$work/still.ppm" "$w" "$h"
touch -r "$work/files/logo.jpg" "$work/stamp"
chmod u+w "$work/files/logo.jpg" "$work/files/booting_warning.jpg"
magick "$work/still.ppm" "${jpeg[@]}" "$work/files/logo.jpg"
[ "$(size "$work/files/logo.jpg")" = "$w $h" ] || die "eos still wrote ${w}x$h? got $(size "$work/files/logo.jpg")"

read -r w h < <(size "$work/files/booting_warning.jpg")
magick -size "${w}x$h" xc:black "${jpeg[@]}" "$work/files/booting_warning.jpg"
touch -r "$work/stamp" "$work/files/logo.jpg" "$work/files/booting_warning.jpg"
chmod 444 "$work/files/logo.jpg" "$work/files/booting_warning.jpg"

mkdir -p "$out"
new="$out/up_param.bin"
(cd "$work/files" && tar --format=gnu --owner=dpi:1000 --group=dpi:1000 --mode=0444 \
  -cf "$new" -T "$work/order")
part="$(stat -c %s "$img")"
used="$(stat -c %s "$new")"
if [ "$used" -gt "$part" ]; then
  rm -f "$new"
  die "the new image ($used bytes) is larger than the partition ($part bytes)"
fi
# Same size as the partition, zero-padded like the original.
truncate -s "$part" "$new"

tar -cf "$out/AP_up_param.tar" -C "$out" up_param.bin
cp "$img" "$work/up_param.bin"
tar -cf "$out/AP_up_param_rollback.tar" -C "$work" up_param.bin

echo "up-param: $new built from $img ($used of $part bytes used)"
echo "up-param: up_param is a bootloader partition; flash only with the owner's go-ahead"
echo "up-param: phone in download mode (power off, hold Vol Up + Vol Down, plug USB, press Vol Up), then:"
echo "up-param:   flash:    odin4 -a $out/AP_up_param.tar --reboot"
echo "up-param:   rollback: odin4 -a $out/AP_up_param_rollback.tar --reboot"
