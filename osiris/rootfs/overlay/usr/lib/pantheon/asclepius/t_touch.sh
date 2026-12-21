#!/bin/sh
# Touch: the touch panel's input device exists (TOUCH_NAME, its name in /proc/bus/input/devices).
# Whether touches arrive needs a finger.
[ -n "${TOUCH_NAME:-}" ] || {
  echo "TOUCH_NAME not set"
  exit 2
}
if grep -qxF "N: Name=\"$TOUCH_NAME\"" "${PANTHEON_PROCFS:-/proc}/bus/input/devices"; then
  echo "$TOUCH_NAME found"
else
  echo "no input device named $TOUCH_NAME"
  exit 1
fi
