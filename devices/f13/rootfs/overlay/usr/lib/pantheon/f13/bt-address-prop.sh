#!/bin/sh
# Runs before bluebinder. Waits for the vendor Bluetooth HAL (Droidian's waitforservice matches
# wlbtd, which starts earlier), then sets the HAL's address property from efs, so the controller
# gets the phone's own address instead of a random one.
set -eu
src="${BT_ADDR_FILE:-/mnt/vendor/efs/bluetooth/bt_addr}"
getprop="${GETPROP:-lxc-attach -n android -- /system/bin/getprop}"
setprop="${SETPROP:-lxc-attach -n android -- /system/bin/setprop}"
wait="${BT_HAL_WAIT:-45}"

addr="$(head -n 1 "$src")"
echo "$addr" | grep -qiE '^([0-9a-f]{2}:){5}[0-9a-f]{2}$' || {
  echo "no Bluetooth address in $src" >&2
  exit 1
}
i=0
until [ "$($getprop init.svc.vendor.bluetooth-1-0 2>/dev/null)" = running ]; do
  i=$((i + 1))
  [ "$i" -lt "$wait" ] || {
    echo "the Bluetooth HAL (vendor.bluetooth-1-0) did not start within ${wait}s" >&2
    exit 1
  }
  sleep 1
done
$setprop persist.service.bdroid.bdaddr "$addr"
