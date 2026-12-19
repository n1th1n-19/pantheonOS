#!/bin/sh
# Turns the phone's USB port into a network link (RNDIS) so a PC reaches it at 172.16.42.1, and
# hands the PC 172.16.42.2 over DHCP. Uses Samsung's android_usb interface when present, else configfs.
# Usage: usb-net.sh start|stop
# PANTHEON_CONFIGFS, PANTHEON_SYSFS: alternative roots (tests); PANTHEON_DRY_NET=1 skips ip/dnsmasq.
set -eu

CONFIGFS="${PANTHEON_CONFIGFS:-/sys/kernel/config}"
SYSFS="${PANTHEON_SYSFS:-/sys}"
GADGET="$CONFIGFS/usb_gadget/pantheon"
ANDROID_USB="$SYSFS/class/android_usb/android0"
PHONE_IP=172.16.42.1
PC_IP=172.16.42.2

write() { printf '%s' "$2" >"$1"; }

configfs_start() {
  mkdir -p "$GADGET/strings/0x409" "$GADGET/functions/rndis.usb0" "$GADGET/configs/c.1/strings/0x409"
  write "$GADGET/idVendor" 0x18d1
  write "$GADGET/idProduct" 0xd001
  write "$GADGET/strings/0x409/manufacturer" "PantheonOS"
  write "$GADGET/strings/0x409/product" "PantheonOS"
  write "$GADGET/strings/0x409/serialnumber" "$(cat /etc/machine-id 2>/dev/null || echo pantheon)"
  write "$GADGET/configs/c.1/strings/0x409/configuration" rndis
  [ -L "$GADGET/configs/c.1/rndis.usb0" ] || ln -s "$GADGET/functions/rndis.usb0" "$GADGET/configs/c.1/rndis.usb0"
  udc=""
  for c in "$SYSFS"/class/udc/*; do
    case "${c##*/}" in *dummy* | '*') ;; *)
      udc="${c##*/}"
      break
      ;;
    esac
  done
  [ -n "$udc" ] || {
    echo "usb-net: no USB device controller in $SYSFS/class/udc" >&2
    exit 1
  }
  write "$GADGET/UDC" "$udc"
  # The function reports its network interface; Samsung kernels do not always call it usb0.
  IFACE="$(cat "$GADGET/functions/rndis.usb0/ifname" 2>/dev/null || true)"
  case "$IFACE" in "" | unnamed*) IFACE=usb0 ;; esac
}

android_usb_start() {
  write "$ANDROID_USB/enable" 0
  write "$ANDROID_USB/idVendor" 18d1
  write "$ANDROID_USB/idProduct" d001
  write "$ANDROID_USB/iProduct" "PantheonOS"
  write "$ANDROID_USB/functions" rndis
  write "$ANDROID_USB/enable" 1
  IFACE=rndis0
}

network_up() {
  [ "${PANTHEON_DRY_NET:-0}" = 1 ] && return
  ip link set "$IFACE" up
  ip addr replace "$PHONE_IP/24" dev "$IFACE"
  dnsmasq --interface="$IFACE" --bind-interfaces --port=0 --leasefile-ro \
    --dhcp-range="$PC_IP,$PC_IP,255.255.255.0,12h" --pid-file=/run/pantheon-usb-dnsmasq.pid
}

# Keep a record on the phone: this link is the only way in, so a failure must be readable later.
if [ -z "${PANTHEON_CONFIGFS:-}" ]; then
  exec >>/var/log/pantheon-usb-net.log 2>&1
  date
  set -x
fi

case "${1:-}" in
  start)
    # android_usb first, the order Halium's ramdisk uses: on the F13 the configfs gadget enumerates
    # but passes no data, while android_usb works.
    if [ -d "$ANDROID_USB" ]; then
      android_usb_start
    elif [ -d "$CONFIGFS/usb_gadget" ]; then
      configfs_start
    else
      echo "usb-net: no USB gadget support (neither configfs nor android_usb)" >&2
      exit 1
    fi
    network_up
    echo "usb-net: phone at $PHONE_IP on $IFACE; the PC gets $PC_IP"
    ;;
  stop)
    [ -f /run/pantheon-usb-dnsmasq.pid ] && kill "$(cat /run/pantheon-usb-dnsmasq.pid)" 2>/dev/null || true
    if [ -d "$GADGET" ]; then write "$GADGET/UDC" ""; fi
    if [ -d "$ANDROID_USB" ]; then write "$ANDROID_USB/enable" 0; fi
    ;;
  *)
    echo "usage: usb-net.sh start|stop" >&2
    exit 2
    ;;
esac
