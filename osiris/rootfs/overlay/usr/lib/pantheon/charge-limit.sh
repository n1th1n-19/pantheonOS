#!/bin/sh
# Thor: caps the battery charge, so a phone that stays plugged in does not sit at 100 %, which
# wears the battery fastest. Kernels forget the cap at reboot, so this runs at every boot.
# /etc/pantheon/charge-limit.conf may set LIMIT (percent, default 80) and KNOB (the sysfs file
# that takes it; a phone's rootfs overlay sets this). Without KNOB, the standard
# charge_control_end_threshold of the first power supply that has one is used.
# PANTHEON_CHARGE_CONF, PANTHEON_SYSFS: alternative paths (tests).
set -eu

conf="${PANTHEON_CHARGE_CONF:-/etc/pantheon/charge-limit.conf}"
sysfs="${PANTHEON_SYSFS:-/sys}"

value() { [ ! -f "$conf" ] || sed -n "s/^$1=//p" "$conf" | tail -1; }

limit="$(value LIMIT)"
limit="${limit:-80}"
case "$limit" in
  '' | *[!0-9]*) limit=0 ;;
esac
[ "$limit" -ge 1 ] && [ "$limit" -le 100 ] || {
  echo "charge-limit: LIMIT must be a percent from 1 to 100 (in $conf)" >&2
  exit 1
}

knob="$(value KNOB)"
if [ -z "$knob" ]; then
  for f in "$sysfs"/class/power_supply/*/charge_control_end_threshold; do
    [ -e "$f" ] && knob="$f" && break
  done
fi
[ -n "$knob" ] && [ -e "$knob" ] || {
  echo "charge-limit: no charge limit knob on this phone, charging to 100 %"
  exit 0
}
echo "$limit" >"$knob"
echo "charge-limit: battery charges to $limit % ($knob)"
