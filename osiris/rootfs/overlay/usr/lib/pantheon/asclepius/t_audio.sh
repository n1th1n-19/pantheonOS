#!/bin/sh
# Audio and microphone: plays a 1 kHz tone on AUDIO_SINK while AUDIO_SOURCE records, then
# measures the tone in the recording (Goertzel) against 700 Hz and 1500 Hz. Makes a short beep.
[ -n "${AUDIO_SINK:-}" ] && [ -n "${AUDIO_SOURCE:-}" ] || {
  echo "AUDIO_SINK or AUDIO_SOURCE not set"
  exit 2
}
rate=16000
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

timeout 3 parec -d "$AUDIO_SOURCE" --raw --format=s16le --rate=$rate --channels=1 >"$tmp/heard.raw" &
recorder=$!
sleep 0.5
LC_ALL=C awk -v rate=$rate 'BEGIN {
  for (i = 0; i < rate * 1.5; i++) {
    v = int(16384 * sin(2 * 3.14159265 * 1000 * i / rate))
    if (v < 0) v += 65536
    printf "%c%c", v % 256, int(v / 256)
  }
}' | pacat -d "$AUDIO_SINK" --raw --format=s16le --rate=$rate --channels=1
wait "$recorder"

# amplitude of frequency f in the recording, as a fraction of full scale
od -An -v -td2 -w2 "$tmp/heard.raw" | awk -v rate=$rate '
  function level(f, w, c, s0, s1, s2, i) {
    w = 2 * 3.14159265 * f / rate
    c = 2 * cos(w)
    s1 = s2 = 0
    for (i = 1; i <= n; i++) { s0 = x[i] + c * s1 - s2; s2 = s1; s1 = s0 }
    return sqrt(s1 * s1 + s2 * s2 - c * s1 * s2) * 2 / n / 32768
  }
  { x[++n] = $1 }
  END {
    if (n == 0) { print "the microphone recorded nothing"; exit 1 }
    tone = level(1000)
    off = level(700) + level(1500)
    printf "1 kHz at %.4f of full scale, 700 + 1500 Hz at %.4f\n", tone, off
    exit !(tone > 0.01 && tone > 10 * off)
  }'
