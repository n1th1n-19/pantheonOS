#!/usr/bin/env bash
# Fails when a commit in RANGE carries AI attribution (project rule, see CONTRIBUTING.md).
# Usage: trailers.sh <git-range>
set -euo pipefail

range="${1:?usage: trailers.sh <git-range>}"
# Match AI tools by their bot addresses and exact product names, not by human first names.
readonly AI_RE='^co-authored-by:.*(@anthropic\.com|@openai\.com|copilot|cursoragent|devin-ai|\[bot\]@)|^co-authored-by: *(claude( (code|opus|sonnet|haiku|fable)[^<]*)?|chatgpt|codex|gemini|github copilot) *<|generated with|🤖'

bad=0
for sha in $(git rev-list "$range"); do
  if grep -qiE "$AI_RE" <<<"$(git log -1 --format=%B "$sha")"; then
    echo "trailers: commit $(git rev-parse --short "$sha") has AI attribution; remove it and amend"
    bad=1
  fi
done
exit "$bad"
