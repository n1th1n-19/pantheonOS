#!/bin/sh
# Bluetooth: BlueZ has a controller with a public address. A random one means the phone's own
# address was not read (on the F13, pantheon-bt-address.service).
line="$(bluetoothctl show 2>&1 | grep -m 1 '^Controller ')"
case $line in
  *"(public)") echo "${line#Controller }" ;;
  "")
    echo "no controller"
    exit 1
    ;;
  *)
    echo "${line#Controller }, not the phone's own address"
    exit 1
    ;;
esac
