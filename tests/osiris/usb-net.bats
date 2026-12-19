#!/usr/bin/env bats
# osiris/rootfs/overlay/usr/lib/pantheon/usb-net.sh turns on the USB network gadget (RNDIS) so a PC
# reaches the phone at 172.16.42.1. Tested against a fake configfs and sysfs tree.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  SCRIPT="$REPO/osiris/rootfs/overlay/usr/lib/pantheon/usb-net.sh"
  T="$(mktemp -d)"
  mkdir -p "$T/config/usb_gadget" "$T/sys/class/udc/13600000.dwc3"
  export PANTHEON_CONFIGFS="$T/config" PANTHEON_SYSFS="$T/sys" PANTHEON_DRY_NET=1
}

teardown() { rm -rf "$T"; }

@test "configfs: creates an RNDIS gadget bound to the phone's USB controller" {
  run "$SCRIPT" start
  [ "$status" -eq 0 ]
  g="$T/config/usb_gadget/pantheon"
  [ -d "$g/functions/rndis.usb0" ]
  [ -L "$g/configs/c.1/rndis.usb0" ]
  [ "$(cat "$g/UDC")" = "13600000.dwc3" ]
  [ "$(cat "$g/strings/0x409/product")" = "PantheonOS" ]
}

@test "uses the interface name the RNDIS function reports, not a guess" {
  mkdir -p "$T/config/usb_gadget/pantheon/functions/rndis.usb0"
  echo rndis0 >"$T/config/usb_gadget/pantheon/functions/rndis.usb0/ifname"
  run "$SCRIPT" start
  [ "$status" -eq 0 ]
  [[ "$output" == *"on rndis0"* ]]
}

@test "prints the address the PC should use" {
  run "$SCRIPT" start
  [[ "$output" == *"172.16.42.1"* ]]
}

@test "prefers android_usb when both exist (Samsung's configfs gadget passes no data)" {
  mkdir -p "$T/sys/class/android_usb/android0"
  run "$SCRIPT" start
  [ "$status" -eq 0 ]
  [ "$(cat "$T/sys/class/android_usb/android0/functions")" = "rndis" ]
  [ ! -d "$T/config/usb_gadget/pantheon" ]
}

@test "falls back to android_usb when there is no configfs gadget directory" {
  rm -rf "$T/config/usb_gadget"
  mkdir -p "$T/sys/class/android_usb/android0"
  run "$SCRIPT" start
  [ "$status" -eq 0 ]
  [ "$(cat "$T/sys/class/android_usb/android0/functions")" = "rndis" ]
  [ "$(cat "$T/sys/class/android_usb/android0/enable")" = "1" ]
}

@test "fails clearly when the phone has no USB gadget support" {
  rm -rf "$T/config/usb_gadget"
  run "$SCRIPT" start
  [ "$status" -ne 0 ]
  [[ "$output" == *"no USB gadget"* ]]
}

@test "stop unbinds the configfs gadget" {
  "$SCRIPT" start
  run "$SCRIPT" stop
  [ "$status" -eq 0 ]
  [ -z "$(cat "$T/config/usb_gadget/pantheon/UDC")" ]
}
