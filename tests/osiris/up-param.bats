#!/usr/bin/env bats
# osiris/up-param.sh builds a new up_param image for Samsung phones from a verified Isis backup:
# the bootloader's logo.jpg becomes Eos's first frame, booting_warning.jpg becomes black, and
# every other file stays byte for byte. It also builds a rollback tar of the backup. It never
# flashes; it prints the odin4 commands.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  SCRIPT="$REPO/osiris/up-param.sh"
  T="$(mktemp -d)"
  mkdir -p "$T/bin" "$T/src" "$T/backup"
  PATH="$T/bin:$PATH"
  # ImageMagick 6 (Ubuntu CI) has convert and identify instead of magick
  if ! command -v magick >/dev/null; then
    # shellcheck disable=SC2016 # expands in the shim, not here
    printf '#!/bin/sh\nif [ "$1" = identify ]; then shift; exec identify "$@"; fi\nexec convert "$@"\n' >"$T/bin/magick"
    chmod +x "$T/bin/magick"
  fi
  # fake eos: a grey still of the size asked for
  cat >"$T/bin/eos" <<'SH'
#!/bin/sh
[ "$1" = still ] || exit 2
magick -size "$3x$4" xc:'#808080' "$2"
SH
  printf '#!/bin/sh\necho "$@" >>"%s/odin4.calls"\n' "$T" >"$T/bin/odin4"
  chmod +x "$T/bin/eos" "$T/bin/odin4"
  magick -size 108x240 xc:white -quality 100 "$T/src/logo.jpg"
  magick -size 93x43 xc:red -quality 96 "$T/src/booting_warning.jpg"
  magick -size 20x20 xc:blue "$T/src/download.jpg"
  (cd "$T/src" && tar --format=gnu --owner=dpi:1000 --group=dpi:1000 --mode=0444 \
    -cf "$T/backup/up_param.img" download.jpg logo.jpg booting_warning.jpg)
  truncate -s 65536 "$T/backup/up_param.img"
  (cd "$T/backup" && sha256sum up_param.img >SHA256SUMS)
}

teardown() { rm -rf "$T"; }

@test "replaces the logo and the warning and keeps every other file" {
  run "$SCRIPT" "$T/backup" --out "$T/out"
  [ "$status" -eq 0 ]
  mkdir "$T/x"
  tar -xf "$T/out/up_param.bin" -C "$T/x"
  [ "$(tar -tf "$T/out/up_param.bin")" = "$(tar -tf "$T/backup/up_param.img")" ]
  cmp "$T/src/download.jpg" "$T/x/download.jpg"
  [ "$(magick identify -format %wx%h "$T/x/logo.jpg")" = 108x240 ]
  [ "$(magick identify -format %wx%h "$T/x/booting_warning.jpg")" = 93x43 ]
  [ "$(magick "$T/x/logo.jpg" -format '%[fx:round(mean*255)]' info:)" = 128 ]
  [ "$(magick "$T/x/booting_warning.jpg" -format '%[fx:round(maxima*255)]' info:)" = 0 ]
}

@test "keeps the bootloader's tar format, owner and mode, and baseline JPEGs" {
  run "$SCRIPT" "$T/backup" --out "$T/out"
  [ "$status" -eq 0 ]
  [ "$(dd if="$T/out/up_param.bin" bs=1 skip=257 count=8 status=none | od -An -c | tr -s ' ')" = " u s t a r \0" ]
  tar -tv --numeric-owner -f "$T/out/up_param.bin" | grep -q '^-r--r--r-- 1000/1000 .* logo.jpg$'
  mkdir "$T/x"
  tar -xf "$T/out/up_param.bin" -C "$T/x"
  [ "$(magick identify -format '%[interlace]' "$T/x/logo.jpg")" = None ]
  # three colour channels, like Samsung's own images; a black image would otherwise go greyscale
  [ "$(magick identify -format '%[jpeg:sampling-factor]' "$T/x/booting_warning.jpg")" = 1x1,1x1,1x1 ]
  [ "$(magick identify -format '%[jpeg:sampling-factor]' "$T/x/logo.jpg")" = 1x1,1x1,1x1 ]
}

@test "pads the image to the partition size" {
  run "$SCRIPT" "$T/backup" --out "$T/out"
  [ "$status" -eq 0 ]
  [ "$(stat -c %s "$T/out/up_param.bin")" = 65536 ]
}

@test "builds a rollback tar from the backup itself" {
  run "$SCRIPT" "$T/backup" --out "$T/out"
  [ "$status" -eq 0 ]
  mkdir "$T/r"
  tar -xf "$T/out/AP_up_param_rollback.tar" -C "$T/r"
  cmp "$T/r/up_param.bin" "$T/backup/up_param.img"
  tar -xf "$T/out/AP_up_param.tar" -C "$T/r"
  cmp "$T/r/up_param.bin" "$T/out/up_param.bin"
}

@test "prints the odin4 commands and never runs odin4" {
  run "$SCRIPT" "$T/backup" --out "$T/out"
  [ "$status" -eq 0 ]
  [[ "$output" == *"odin4 -a $T/out/AP_up_param.tar --reboot"* ]]
  [[ "$output" == *"odin4 -a $T/out/AP_up_param_rollback.tar --reboot"* ]]
  [ ! -e "$T/odin4.calls" ]
}

@test "refuses a backup whose hash does not match" {
  printf x | dd of="$T/backup/up_param.img" bs=1 seek=40000 conv=notrunc status=none
  run "$SCRIPT" "$T/backup" --out "$T/out"
  [ "$status" -eq 1 ]
  [[ "$output" == *"hash"* ]]
  [ ! -e "$T/out/AP_up_param.tar" ]
}

@test "refuses an image without the logo" {
  (cd "$T/src" && tar --format=gnu -cf "$T/backup/up_param.img" download.jpg booting_warning.jpg)
  (cd "$T/backup" && sha256sum up_param.img >SHA256SUMS)
  run "$SCRIPT" "$T/backup" --out "$T/out"
  [ "$status" -eq 1 ]
  [[ "$output" == *"logo.jpg"* ]]
}

@test "refuses a result larger than the partition" {
  truncate -s 0 "$T/backup/up_param.img"
  (cd "$T/src" && tar --format=gnu -cf "$T/backup/up_param.img" download.jpg logo.jpg booting_warning.jpg)
  (cd "$T/backup" && sha256sum up_param.img >SHA256SUMS)
  # noise does not compress, so the new logo outgrows the original
  # shellcheck disable=SC2016 # expands in the fake, not here
  printf '#!/bin/sh\nmagick -size "$3x$4" xc: +noise Random "$2"\n' >"$T/bin/eos"
  run "$SCRIPT" "$T/backup" --out "$T/out"
  [ "$status" -eq 1 ]
  [[ "$output" == *"larger"* ]]
}

@test "refuses unknown options" {
  run "$SCRIPT" "$T/backup" --bogus
  [ "$status" -eq 2 ]
}
