#!/bin/sh
# Display: a panel backlight exists and the vendor hwcomposer service runs in the container.
# Whether a picture shows needs a person; this catches the service or the panel missing.
sysfs="${PANTHEON_SYSFS:-/sys}"
light=
for b in "$sysfs"/class/backlight/*/max_brightness; do
  [ -r "$b" ] && [ "$(cat "$b")" -gt 0 ] && light="${b%/max_brightness}" && break
done
[ -n "$light" ] || {
  echo "no backlight"
  exit 1
}
svc="$(getprop | sed -n 's/^\[init\.svc\.\(vendor\.hwcomposer[^]]*\)\]: \[running\]$/\1/p' | head -n 1)"
[ -n "$svc" ] || {
  echo "the hwcomposer service is not running"
  exit 1
}
echo "$svc running, backlight ${light##*/}"
