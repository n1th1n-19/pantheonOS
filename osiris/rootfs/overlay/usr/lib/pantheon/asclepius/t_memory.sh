#!/bin/sh
# Memory in use and available. Run with the phone idle to get the idle figure.
awk '/^MemTotal:/ { t = $2 } /^MemAvailable:/ { a = $2 }
  END { printf "%d MiB used, %d MiB available of %d MiB\n", (t - a) / 1024 + 0.5, a / 1024 + 0.5, t / 1024 + 0.5 }' \
  "${PANTHEON_PROCFS:-/proc}/meminfo"
