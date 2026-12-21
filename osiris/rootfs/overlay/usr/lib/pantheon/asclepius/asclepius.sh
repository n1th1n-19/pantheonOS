#!/bin/sh
# Asclepius: tests each part of a running phone and prints one line per part. Run it as the owner
# (camera and audio need the owner's groups and PulseAudio). Each t_*.sh beside this script tests
# one part: it prints one line and exits 0 (pass), 1 (fail) or 2 (skip, the phone does not
# configure it). /etc/pantheon/asclepius.conf, from the phone's rootfs overlay, sets the values
# the parts need. Exits 1 when a part fails.
# ASCLEPIUS_CONF, ASCLEPIUS_TIMEOUT (seconds per part): alternatives (tests).
set -u

dir="$(dirname "$(readlink -f "$0")")"
conf="${ASCLEPIUS_CONF:-/etc/pantheon/asclepius.conf}"
limit="${ASCLEPIUS_TIMEOUT:-60}"
if [ -r "$conf" ]; then
  set -a
  # shellcheck disable=SC1090
  . "$conf"
  set +a
fi

echo "Asclepius on $(hostname), kernel $(uname -r), $(date -u +%Y-%m-%dT%H:%MZ)"
failed=0
for t in "$dir"/t_*.sh; do
  [ -x "$t" ] || continue
  name="${t##*/t_}"
  name="${name%.sh}"
  out="$(timeout "$limit" "$t" 2>/dev/null)"
  rc=$?
  line="$(printf '%s\n' "$out" | tail -n 1)"
  case $rc in
    0) result=PASS ;;
    2) result=SKIP ;;
    124)
      result=FAIL
      line="timed out after $limit s"
      ;;
    *) result=FAIL ;;
  esac
  [ "$result" != FAIL ] || failed=1
  printf '%s  %s  %s\n' "$result" "$name" "$line"
done
exit "$failed"
