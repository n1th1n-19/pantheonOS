#!/bin/sh
# Wi-Fi: the interface (WIFI_IFACE, default wlan0) is connected.
iface="${WIFI_IFACE:-wlan0}"
state="$(nmcli -t -f DEVICE,STATE device | sed -n "s/^$iface://p")"
if [ "$state" = connected ]; then
  echo "$iface connected"
else
  echo "$iface ${state:-missing}"
  exit 1
fi
