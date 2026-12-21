#!/usr/bin/env bats
# shellcheck disable=SC2016 # the fakes below keep $ literal on purpose
# osiris/rootfs/local-debs.sh runs in the image chroot: it replaces installed packages with the local
# builds in a folder (libhybris from hephaestus/libhybris.sh) and holds them, leaving the rest out.

bats_require_minimum_version 1.5.0

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  SCRIPT="$REPO/osiris/rootfs/local-debs.sh"
  T="$(mktemp -d)"
  mkdir -p "$T/bin" "$T/debs"
  export LOG="$T/log" PATH="$T/bin:$PATH"
  # fakes: a .deb's package name is the part of its file name before the first _, its
  # architecture the part after the last _
  printf '#!/bin/sh\ncase "$3" in Architecture) basename "$2" .deb | rev | cut -d_ -f1 | rev ;; *) basename "$2" | cut -d_ -f1 ;; esac\n' >"$T/bin/dpkg-deb"
  printf '#!/bin/sh\ncase "$1" in --print-architecture) echo armhf ;; *) echo "dpkg $*" >>"$LOG" ;; esac\n' >"$T/bin/dpkg"
  printf '#!/bin/sh\ncase "$3" in libhybris|libhybris-common1) echo "install ok installed" ;; *) exit 1 ;; esac\n' >"$T/bin/dpkg-query"
  printf '#!/bin/sh\necho "apt-get $*" >>"$LOG"\n' >"$T/bin/apt-get"
  printf '#!/bin/sh\necho "apt-mark $*" >>"$LOG"\n' >"$T/bin/apt-mark"
  chmod +x "$T/bin/"*
  touch "$T/debs/libhybris_1_armhf.deb" "$T/debs/libhybris-common1_1_armhf.deb" "$T/debs/libhybris-test_1_armhf.deb"
}

teardown() { rm -rf "$T"; }

@test "installs and holds only the local builds of packages already installed" {
  run "$SCRIPT" "$T/debs"
  [ "$status" -eq 0 ]
  grep "^apt-get install -y --allow-downgrades " "$LOG" | grep -q "$T/debs/libhybris_1_armhf.deb"
  grep "^apt-get install" "$LOG" | grep -q "$T/debs/libhybris-common1_1_armhf.deb"
  grep "^apt-mark hold " "$LOG" | grep -qw libhybris-common1
  run ! grep -q libhybris-test "$LOG"
}

@test "installs PantheonOS's own packages even when nothing installed them yet" {
  touch "$T/debs/pantheon-minimedia32_1_armhf.deb"
  run "$SCRIPT" "$T/debs"
  [ "$status" -eq 0 ]
  grep "^apt-get install" "$LOG" | grep -q "$T/debs/pantheon-minimedia32_1_armhf.deb"
  grep "^apt-mark hold " "$LOG" | grep -qw pantheon-minimedia32
}

@test "does nothing for an empty folder" {
  rm "$T/debs/"*
  run "$SCRIPT" "$T/debs"
  [ "$status" -eq 0 ]
  [ ! -e "$LOG" ]
}

@test "adds a foreign architecture its packages need before installing them" {
  # pantheon-athena is arm64 on an armhf system; setup.sh adds arm64 only later in the recipe
  touch "$T/debs/pantheon-athena_1_arm64.deb" "$T/debs/pantheon-tools_1_all.deb"
  run "$SCRIPT" "$T/debs"
  [ "$status" -eq 0 ]
  [ "$(grep -c '^dpkg --add-architecture' "$LOG")" -eq 1 ]
  [ "$(head -1 "$LOG")" = "dpkg --add-architecture arm64" ]
}
