#!/bin/sh
# Called by Droidian's bluebinder_post.sh: copies the F13's Bluetooth address from efs (the file
# ro.bt.bdaddr_path names) to where bluebinder reads it. getprop returns nothing inside the service.
set -eu
src="${BT_ADDR_FILE:-/mnt/vendor/efs/bluetooth/bt_addr}"
out="${BT_BOARD_ADDRESS:-/var/lib/bluetooth/board-address}"
addr="$(head -n 1 "$src")"
echo "$addr" | grep -qiE '^([0-9a-f]{2}:){5}[0-9a-f]{2}$' || {
  echo "no Bluetooth address in $src" >&2
  exit 1
}
mkdir -p "$(dirname "$out")"
echo "$addr" >"$out"
