#!/bin/sh
# Waits until Android's hwcomposer service runs in the Halium container, so phoc can open the
# display. Matches any hwcomposer version (init.svc.vendor.hwcomposer-2-2, -2-4, ...).
# PANTHEON_WAIT_SECONDS: how long to wait (default 60).
set -u

left=$((${PANTHEON_WAIT_SECONDS:-60} * 5))
while [ "$left" -gt 0 ]; do
  if getprop 2>/dev/null | grep -Eq '^\[init\.svc\.vendor\.hwcomposer[^]]*\]: \[running\]'; then
    exit 0
  fi
  sleep 0.2
  left=$((left - 1))
done
echo "wait-hwcomposer: no hwcomposer service running after ${PANTHEON_WAIT_SECONDS:-60} s" >&2
exit 1
