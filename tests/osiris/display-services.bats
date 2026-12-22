#!/usr/bin/env bats
# pantheon-phoc.service starts phoc on the hwcomposer backend. phoc can only start once Android's
# hwcomposer service runs, so wait-hwcomposer.sh waits for it first. Eos (the boot splash) and Ra
# (the interface) are phoc's clients; Ra stops Eos once Ra has drawn.

bats_require_minimum_version 1.5.0

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  D="$REPO/osiris/rootfs/overlay/etc/systemd/system"
  U="$D/pantheon-phoc.service"
  E="$D/pantheon-eos.service"
  R="$D/pantheon-ra.service"
  HAND="$REPO/osiris/rootfs/overlay/usr/lib/pantheon/hand-over.sh"
  WAIT="$REPO/osiris/rootfs/overlay/usr/lib/pantheon/wait-hwcomposer.sh"
  T="$(mktemp -d)"
  mkdir "$T/bin"
  PATH="$T/bin:$PATH"
  # the phoc unit sets no WAYLAND_DISPLAY; do not inherit the desktop's
  unset WAYLAND_DISPLAY
}

teardown() { rm -rf "$T"; }

fake_getprop() {
  printf '#!/bin/sh\nprintf "%%s\\n" %s\n' "$1" >"$T/bin/getprop"
  chmod +x "$T/bin/getprop"
}

@test "runs phoc on hwcomposer on its own, so Eos can exit and leave it running" {
  grep -qx 'ExecStart=/usr/bin/phoc' "$U"
  grep -qx 'ExecStartPost=/usr/lib/pantheon/wait-wayland.sh' "$U"
  grep -qx 'Environment=WLR_BACKENDS=hwcomposer,libinput' "$U"
  grep -qx 'Environment=EGL_PLATFORM=hwcomposer' "$U"
  grep -qx 'Environment=XDG_RUNTIME_DIR=/run/pantheon-display' "$U"
  grep -qx 'RuntimeDirectory=pantheon-display' "$U"
}

@test "waits for hwcomposer, starts only with phoc installed, and is enabled" {
  grep -qx 'ExecStartPre=/usr/lib/pantheon/wait-hwcomposer.sh' "$U"
  # getprop needs libhybris, which finds bionic only after the APEX mount
  grep -qx 'After=lxc@android.service pantheon-apex.service' "$U"
  grep -qx 'ConditionPathExists=/usr/bin/phoc' "$U"
  grep -qx 'Restart=on-failure' "$U"
  grep -q 'pantheon-phoc.service' "$REPO/osiris/rootfs/setup.sh"
}

@test "Eos and Ra are clients of phoc and go down with it" {
  for u in "$E" "$R"; do
    grep -qx 'BindsTo=pantheon-phoc.service' "$u"
    grep -qx 'Environment=XDG_RUNTIME_DIR=/run/pantheon-display' "$u"
    grep -qx 'Environment=WAYLAND_DISPLAY=wayland-0' "$u"
    grep -qx 'Restart=on-failure' "$u"
    grep -qx 'WantedBy=graphical.target' "$u"
  done
  grep -qx 'ExecStart=/usr/bin/eos run' "$E"
  grep -qx 'After=pantheon-phoc.service' "$E"
  grep -qx 'ConditionPathExists=/usr/bin/eos' "$E"
  grep -q 'pantheon-eos.service' "$REPO/osiris/rootfs/setup.sh"
}

@test "Ra reports ready after its first frame, then hands over from Eos" {
  grep -qx 'ExecStart=/usr/bin/ra run' "$R"
  grep -qx 'Type=notify' "$R"
  grep -qx 'After=pantheon-phoc.service pantheon-eos.service' "$R"
  grep -qx 'ExecStartPost=/usr/lib/pantheon/hand-over.sh' "$R"
  grep -qx 'ConditionPathExists=/usr/bin/ra' "$R"
  grep -q 'pantheon-ra.service' "$REPO/osiris/rootfs/setup.sh"
}

@test "Ra's socket is in a folder the video group can reach" {
  # /run/pantheon-display is root only; Thoth runs as the user
  grep -qx 'RuntimeDirectory=ra' "$R"
  grep -qx 'RuntimeDirectoryMode=0755' "$R"
  grep -qx 'Environment=RA_SOCKET=/run/ra/ra.sock' "$R"
}

fake_handover() {
  # $1: Eos's ActiveEnterTimestampMonotonic in microseconds, $2: uptime in seconds
  # shellcheck disable=SC2016 # expands in the fakes, not here
  printf '#!/bin/sh\nif [ "$1" = show ]; then echo %s; else echo "$@" >>"%s/systemctl.calls"; fi\n' "$1" "$T" >"$T/bin/systemctl"
  # shellcheck disable=SC2016
  printf '#!/bin/sh\necho "$1" >>"%s/sleep.calls"\n' "$T" >"$T/bin/sleep"
  chmod +x "$T/bin/systemctl" "$T/bin/sleep"
  echo "$2 100.0" >"$T/uptime"
}

@test "stops Eos without blocking Ra's start" {
  fake_handover 10000000 20.0
  PANTHEON_UPTIME_FILE="$T/uptime" run "$HAND"
  [ "$status" -eq 0 ]
  [ "$(cat "$T/systemctl.calls")" = "stop --no-block pantheon-eos.service" ]
  [ ! -e "$T/sleep.calls" ]
}

@test "lets Eos finish its intro first" {
  # Eos came up at 10 s, it is now 11 s, and the intro needs 3 s
  fake_handover 10000000 11.0
  PANTHEON_UPTIME_FILE="$T/uptime" run "$HAND"
  [ "$status" -eq 0 ]
  [ "$(cat "$T/sleep.calls")" = 2 ]
  grep -q 'pantheon-eos.service' "$T/systemctl.calls"
}

@test "does not wait for an Eos that never ran" {
  fake_handover 0 5.0
  PANTHEON_UPTIME_FILE="$T/uptime" run "$HAND"
  [ "$status" -eq 0 ]
  [ ! -e "$T/sleep.calls" ]
}

@test "returns once phoc's socket exists" {
  mkdir "$T/run"
  touch "$T/run/wayland-0"
  XDG_RUNTIME_DIR="$T/run" run "$REPO/osiris/rootfs/overlay/usr/lib/pantheon/wait-wayland.sh"
  [ "$status" -eq 0 ]
}

@test "gives up when phoc never opens its socket" {
  mkdir "$T/run"
  XDG_RUNTIME_DIR="$T/run" PANTHEON_WAIT_SECONDS=1 run "$REPO/osiris/rootfs/overlay/usr/lib/pantheon/wait-wayland.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *"wayland-0"* ]]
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
