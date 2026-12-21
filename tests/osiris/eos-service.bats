#!/usr/bin/env bats
# pantheon-eos.service starts phoc on the hwcomposer backend with Eos, the boot splash, as its
# first client. phoc can only start once Android's hwcomposer service runs, so wait-hwcomposer.sh
# waits for it first.

bats_require_minimum_version 1.5.0

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  U="$REPO/osiris/rootfs/overlay/etc/systemd/system/pantheon-eos.service"
  WAIT="$REPO/osiris/rootfs/overlay/usr/lib/pantheon/wait-hwcomposer.sh"
  T="$(mktemp -d)"
  mkdir "$T/bin"
  PATH="$T/bin:$PATH"
}

teardown() { rm -rf "$T"; }

fake_getprop() {
  printf '#!/bin/sh\nprintf "%%s\\n" %s\n' "$1" >"$T/bin/getprop"
  chmod +x "$T/bin/getprop"
}

@test "runs phoc on hwcomposer with Eos as its client" {
  grep -qx 'ExecStart=/usr/bin/phoc -E "/usr/bin/eos run"' "$U"
  grep -qx 'Environment=WLR_BACKENDS=hwcomposer,libinput' "$U"
  grep -qx 'Environment=EGL_PLATFORM=hwcomposer' "$U"
  grep -qx 'Environment=XDG_RUNTIME_DIR=/run/pantheon-display' "$U"
  grep -qx 'RuntimeDirectory=pantheon-display' "$U"
}

@test "waits for hwcomposer, starts only with Eos installed, and is enabled" {
  grep -qx 'ExecStartPre=/usr/lib/pantheon/wait-hwcomposer.sh' "$U"
  # getprop needs libhybris, which finds bionic only after the APEX mount
  grep -qx 'After=lxc@android.service pantheon-apex.service' "$U"
  grep -qx 'ConditionPathExists=/usr/bin/eos' "$U"
  grep -qx 'Restart=on-failure' "$U"
  grep -qx 'WantedBy=graphical.target' "$U"
  grep -q 'pantheon-eos.service' "$REPO/osiris/rootfs/setup.sh"
}

@test "returns once a hwcomposer service runs, whatever its version" {
  fake_getprop "'[init.svc.vendor.audio-hal]: [running]' '[init.svc.vendor.hwcomposer-2-2]: [running]'"
  run "$WAIT"
  [ "$status" -eq 0 ]
}

@test "gives up when hwcomposer never runs" {
  fake_getprop "'[init.svc.vendor.hwcomposer-2-2]: [restarting]'"
  PANTHEON_WAIT_SECONDS=1 run "$WAIT"
  [ "$status" -eq 1 ]
  [[ "$output" == *"hwcomposer"* ]]
}

@test "the image has phoc" {
  grep -qx '      - phoc' "$REPO/osiris/rootfs/pantheon.yaml"
}

@test "keeps getprop's library warnings out of the journal" {
  printf '#!/bin/sh\necho "library libc.so not found" >&2\necho "[init.svc.vendor.hwcomposer-2-4]: [running]"\n' >"$T/bin/getprop"
  chmod +x "$T/bin/getprop"
  run --separate-stderr "$WAIT"
  [ "$status" -eq 0 ]
  [ -z "$stderr" ]
}
