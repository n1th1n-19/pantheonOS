#!/usr/bin/env bash
# Renders assets/word.pgm, the "pantheon" word under the logo, from Inter Medium (SIL OFL 1.1).
# Eos blits it as an alpha mask, so the phone needs no font engine.
# Usage: assets/word.sh [path/to/Inter-Medium.ttf]
set -euo pipefail
font=${1:-/usr/share/fonts/rsms-inter-fonts/Inter-Medium.ttf}
out=$(dirname "$0")/word.pgm
# 61 px type with 0.32 em tracking, the size the design demo shows on a 1080 px wide screen
magick -background black -fill white -font "$font" -pointsize 61 -kerning 19.5 \
  label:pantheon -trim +repage -bordercolor black -border 2 -colorspace gray -depth 8 "$out"
identify "$out"
