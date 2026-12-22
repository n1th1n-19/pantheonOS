#!/bin/sh
# Waits until phoc has opened its Wayland socket, so Eos and Ra can connect as soon as their
# units start. PANTHEON_WAIT_SECONDS: how long to wait (default 30).
set -u

sock="${XDG_RUNTIME_DIR:?}/${WAYLAND_DISPLAY:-wayland-0}"
left=$((${PANTHEON_WAIT_SECONDS:-30} * 5))
while [ "$left" -gt 0 ]; do
  [ -S "$sock" ] || [ -e "$sock" ] && exit 0
  sleep 0.2
  left=$((left - 1))
done
echo "wait-wayland: no $sock after ${PANTHEON_WAIT_SECONDS:-30} s" >&2
exit 1
