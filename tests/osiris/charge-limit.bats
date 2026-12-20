#!/usr/bin/env bats
# osiris/rootfs/overlay/usr/lib/pantheon/charge-limit.sh (Thor) caps the battery charge at boot, so
# a phone that stays plugged in does not sit at 100 %. The phone's knob and the limit come from
# /etc/pantheon/charge-limit.conf; without a knob there, the standard Linux one is used.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  SCRIPT="$REPO/osiris/rootfs/overlay/usr/lib/pantheon/charge-limit.sh"
  T="$(mktemp -d)"
  mkdir -p "$T/sys/class/power_supply/battery"
  export PANTHEON_SYSFS="$T/sys" PANTHEON_CHARGE_CONF="$T/charge-limit.conf"
}

teardown() { rm -rf "$T"; }

@test "writes the limit to the knob the conf names" {
  knob="$T/sys/class/power_supply/battery/batt_full_capacity"
  echo 0 >"$knob"
  printf 'LIMIT=75\nKNOB=%s\n' "$knob" >"$PANTHEON_CHARGE_CONF"
  run "$SCRIPT"
  [ "$status" -eq 0 ]
  [ "$(cat "$knob")" = 75 ]
}

@test "without a knob in the conf, uses the standard charge_control_end_threshold" {
  knob="$T/sys/class/power_supply/battery/charge_control_end_threshold"
  echo 100 >"$knob"
  echo LIMIT=70 >"$PANTHEON_CHARGE_CONF"
  run "$SCRIPT"
  [ "$status" -eq 0 ]
  [ "$(cat "$knob")" = 70 ]
}

@test "the limit is 80 when nothing sets it" {
  knob="$T/sys/class/power_supply/battery/charge_control_end_threshold"
  echo 100 >"$knob"
  run "$SCRIPT"
  [ "$status" -eq 0 ]
  [ "$(cat "$knob")" = 80 ]
}

@test "refuses a limit outside 1 to 100 and writes nothing" {
  knob="$T/sys/class/power_supply/battery/charge_control_end_threshold"
  echo 100 >"$knob"
  for bad in 0 101 abc 8O; do
    echo "LIMIT=$bad" >"$PANTHEON_CHARGE_CONF"
    run "$SCRIPT"
    [ "$status" -eq 1 ]
    [ "$(cat "$knob")" = 100 ]
  done
}

@test "a phone without a charge knob boots on, with a message" {
  run "$SCRIPT"
  [ "$status" -eq 0 ]
  [[ "$output" == *"no charge limit knob"* ]]
}

@test "the image runs it at every boot" {
  unit="$REPO/osiris/rootfs/overlay/etc/systemd/system/pantheon-charge-limit.service"
  grep -qx "ExecStart=/usr/lib/pantheon/charge-limit.sh" "$unit"
  grep -qx "WantedBy=multi-user.target" "$unit"
  grep -q "pantheon-charge-limit.service" "$REPO/osiris/rootfs/setup.sh"
}

@test "the F13 uses Samsung's batt_full_capacity, which keeps USB powering the phone at the limit" {
  conf="$REPO/devices/f13/rootfs/overlay/etc/pantheon/charge-limit.conf"
  grep -qx "KNOB=/sys/class/power_supply/battery/batt_full_capacity" "$conf"
}
