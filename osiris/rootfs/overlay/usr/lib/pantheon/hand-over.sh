#!/bin/sh
# Runs once Ra has drawn its first frame: stops Eos, but not before Eos has been on screen for
# PANTHEON_SPLASH_SECONDS (default 3), so its intro is never cut short.
set -u

intro="${PANTHEON_SPLASH_SECONDS:-3}"
since=$(systemctl show -P ActiveEnterTimestampMonotonic pantheon-eos.service)
now=$(cut -d' ' -f1 "${PANTHEON_UPTIME_FILE:-/proc/uptime}")
left=$(awk -v s="${since:-0}" -v n="$now" -v i="$intro" 'BEGIN { l = (s > 0) ? i - (n - s / 1e6) : 0; if (l > 0) printf "%g", l }')
[ -n "$left" ] && sleep "$left"
# --no-block: this runs inside Ra's start job, which must not wait on another job
systemctl stop --no-block pantheon-eos.service
