#!/usr/bin/env bats
# Asclepius (osiris/rootfs/overlay/usr/lib/pantheon/asclepius) tests each part of a running phone.
# asclepius.sh runs every t_*.sh beside it. A part prints one line and exits 0 (pass), 1 (fail) or
# 2 (skip: the phone's /etc/pantheon/asclepius.conf does not configure it). These tests run the
# parts against a fake sysfs, procfs and fake commands on PATH.

# shellcheck disable=SC2016 # fake commands are written with their own $ references
setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  A="$REPO/osiris/rootfs/overlay/usr/lib/pantheon/asclepius"
  T="$(mktemp -d)"
  mkdir -p "$T/bin" "$T/sys/class/backlight/panel" "$T/sys/class/power_supply/battery" "$T/proc/bus/input"
  export PATH="$T/bin:$PATH" PANTHEON_SYSFS="$T/sys" PANTHEON_PROCFS="$T/proc"
  export ASCLEPIUS_CONF="$T/asclepius.conf" PANTHEON_CHARGE_CONF="$T/charge-limit.conf"
  : >"$ASCLEPIUS_CONF"
  : >"$PANTHEON_CHARGE_CONF"
}

teardown() { rm -rf "$T"; }

# fake NAME BODY: a command on PATH that runs BODY with sh.
fake() {
  printf '#!/bin/sh\n%s\n' "$2" >"$T/bin/$1"
  chmod +x "$T/bin/$1"
}

part() {
  set -a
  # shellcheck disable=SC1090
  . "$ASCLEPIUS_CONF"
  set +a
  run "$A/t_$1.sh"
}

# raw 16-bit mono samples at 16 kHz: a sine at $1 Hz with amplitude $2 (0 for silence), $3 seconds
tone() {
  LC_ALL=C awk -v f="$1" -v a="$2" -v s="$3" 'BEGIN {
    n = 16000 * s
    for (i = 0; i < n; i++) {
      v = int(a * 32767 * sin(2 * 3.14159265 * f * i / 16000))
      if (v < 0) v += 65536
      printf "%c%c", v % 256, int(v / 256)
    }
  }'
}

@test "runner: one line per part, exits 1 when a part fails" {
  d="$T/parts"
  mkdir "$d"
  cp "$A/asclepius.sh" "$d/"
  printf '#!/bin/sh\necho fine\n' >"$d/t_a.sh"
  printf '#!/bin/sh\necho broken\nexit 1\n' >"$d/t_b.sh"
  printf '#!/bin/sh\necho not set up\nexit 2\n' >"$d/t_c.sh"
  chmod +x "$d"/*.sh
  run "$d/asclepius.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *"PASS  a  fine"* ]]
  [[ "$output" == *"FAIL  b  broken"* ]]
  [[ "$output" == *"SKIP  c  not set up"* ]]
}

@test "runner: exits 0 when nothing fails, and passes the conf to the parts" {
  d="$T/parts"
  mkdir "$d"
  cp "$A/asclepius.sh" "$d/"
  printf '#!/bin/sh\necho "$WIFI_IFACE"\n' >"$d/t_a.sh"
  chmod +x "$d"/*.sh
  echo WIFI_IFACE=wlan7 >"$ASCLEPIUS_CONF"
  run "$d/asclepius.sh"
  [ "$status" -eq 0 ]
  [[ "$output" == *"PASS  a  wlan7"* ]]
}

@test "runner: a part that hangs fails after the timeout" {
  d="$T/parts"
  mkdir "$d"
  cp "$A/asclepius.sh" "$d/"
  printf '#!/bin/sh\nsleep 30\n' >"$d/t_a.sh"
  chmod +x "$d"/*.sh
  ASCLEPIUS_TIMEOUT=1 run "$d/asclepius.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *"FAIL  a  timed out after 1 s"* ]]
}

@test "memory: reports used and available memory" {
  printf 'MemTotal:        3780608 kB\nMemFree:         1794560 kB\nMemAvailable:    3186688 kB\n' >"$T/proc/meminfo"
  part memory
  [ "$status" -eq 0 ]
  [ "$output" = "580 MiB used, 3112 MiB available of 3692 MiB" ]
}

@test "display: passes with a backlight and a running hwcomposer" {
  echo 306 >"$T/sys/class/backlight/panel/max_brightness"
  fake getprop 'echo "[init.svc.vendor.hwcomposer-2-2]: [running]"'
  part display
  [ "$status" -eq 0 ]
  [[ "$output" == *"vendor.hwcomposer-2-2 running"* ]]
}

@test "display: fails when the hwcomposer is not running" {
  echo 306 >"$T/sys/class/backlight/panel/max_brightness"
  fake getprop 'echo "[init.svc.vendor.hwcomposer-2-2]: [stopped]"'
  part display
  [ "$status" -eq 1 ]
}

@test "touch: passes when the configured input device exists" {
  printf 'I: Bus=0000\nN: Name="sec_touchscreen"\nH: Handlers=event5\n' >"$T/proc/bus/input/devices"
  echo TOUCH_NAME=sec_touchscreen >"$ASCLEPIUS_CONF"
  part touch
  [ "$status" -eq 0 ]
}

@test "touch: fails without the device, skips without a name" {
  printf 'N: Name="gpio_keys"\n' >"$T/proc/bus/input/devices"
  part touch
  [ "$status" -eq 2 ]
  echo TOUCH_NAME=sec_touchscreen >"$ASCLEPIUS_CONF"
  part touch
  [ "$status" -eq 1 ]
}

@test "charging: passes when the knob holds the configured limit" {
  b="$T/sys/class/power_supply/battery"
  echo 76 >"$b/capacity"
  echo Charging >"$b/status"
  echo 80 >"$b/batt_full_capacity"
  printf 'LIMIT=80\nKNOB=%s\n' "$b/batt_full_capacity" >"$PANTHEON_CHARGE_CONF"
  part charging
  [ "$status" -eq 0 ]
  [ "$output" = "76 %, Charging, capped at 80 %" ]
}

@test "charging: fails when the cap was not applied" {
  b="$T/sys/class/power_supply/battery"
  echo 76 >"$b/capacity"
  echo Charging >"$b/status"
  echo 100 >"$b/charge_control_end_threshold"
  part charging
  [ "$status" -eq 1 ]
}

@test "wifi: passes when the interface is connected" {
  fake nmcli 'printf "wlan0:connected\np2p0:disconnected\n"'
  part wifi
  [ "$status" -eq 0 ]
  fake nmcli 'printf "wlan0:disconnected\n"'
  part wifi
  [ "$status" -eq 1 ]
}

@test "bluetooth: needs a controller with its public address" {
  fake bluetoothctl 'echo "Controller BC:F7:30:D0:CA:23 (public)"'
  part bluetooth
  [ "$status" -eq 0 ]
  fake bluetoothctl 'echo "Controller 5A:11:22:33:44:55 (random)"'
  part bluetooth
  [ "$status" -eq 1 ]
  fake bluetoothctl 'echo "No default controller available"'
  part bluetooth
  [ "$status" -eq 1 ]
}

@test "camera: passes when every configured camera gives a JPEG" {
  fake horus 'while [ "$1" != --out ]; do shift; done; printf "\377\330\377\340" >"$2"'
  echo 'CAMERAS="0 1"' >"$ASCLEPIUS_CONF"
  part camera
  [ "$status" -eq 0 ]
  [ "$output" = "cameras 0 1 gave photos" ]
}

@test "camera: fails when a camera gives no JPEG, skips without cameras" {
  part camera
  [ "$status" -eq 2 ]
  fake horus '[ "$3" = 0 ] || exit 1; while [ "$1" != --out ]; do shift; done; printf "\377\330" >"$2"'
  echo 'CAMERAS="0 1"' >"$ASCLEPIUS_CONF"
  part camera
  [ "$status" -eq 1 ]
  [[ "$output" == *"camera 1"* ]]
}

@test "audio: passes when the microphone hears the tone from the speaker" {
  tone 1000 0.3 3 >"$T/heard.raw"
  fake pacat 'cat >/dev/null'
  fake parec "cat '$T/heard.raw'; sleep 10"
  printf 'AUDIO_SINK=sink.primary-out\nAUDIO_SOURCE=source.droid\n' >"$ASCLEPIUS_CONF"
  part audio
  [ "$status" -eq 0 ]
}

@test "audio: fails on silence and on a tone at another pitch, skips without devices" {
  part audio
  [ "$status" -eq 2 ]
  printf 'AUDIO_SINK=sink.primary-out\nAUDIO_SOURCE=source.droid\n' >"$ASCLEPIUS_CONF"
  fake pacat 'cat >/dev/null'
  tone 1000 0 3 >"$T/heard.raw"
  fake parec "cat '$T/heard.raw'; sleep 10"
  part audio
  [ "$status" -eq 1 ]
  tone 700 0.3 3 >"$T/heard.raw"
  part audio
  [ "$status" -eq 1 ]
}
