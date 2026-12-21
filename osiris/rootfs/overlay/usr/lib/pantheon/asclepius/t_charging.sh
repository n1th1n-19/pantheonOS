#!/bin/sh
# Charging: the battery reports its level and Thor's charge cap (charge-limit.conf) is applied.
sysfs="${PANTHEON_SYSFS:-/sys}"
conf="${PANTHEON_CHARGE_CONF:-/etc/pantheon/charge-limit.conf}"
bat="$sysfs/class/power_supply/battery"

value() { [ ! -f "$conf" ] || sed -n "s/^$1=//p" "$conf" | tail -1; }

limit="$(value LIMIT)"
limit="${limit:-80}"
knob="$(value KNOB)"
knob="${knob:-$bat/charge_control_end_threshold}"
level="$(cat "$bat/capacity" 2>/dev/null)" || {
  echo "no battery at $bat"
  exit 1
}
state="$(cat "$bat/status" 2>/dev/null)"
now="$(cat "$knob" 2>/dev/null)"
if [ "$now" = "$limit" ]; then
  echo "$level %, $state, capped at $limit %"
else
  echo "$level %, $state, cap is ${now:-unreadable} instead of $limit ($knob)"
  exit 1
fi
