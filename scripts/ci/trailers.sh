#!/usr/bin/env bash
# Fails when a commit in RANGE carries AI attribution (project rule, see CONTRIBUTING.md).
# Usage: trailers.sh <git-range>
set -euo pipefail

range="${1:?usage: trailers.sh <git-range>}"
readonly AI_RE='^co-authored-by:.*(claude|anthropic|copilot|openai|chatgpt|gpt-|gemini|codex|cursor|devin)|generated with|🤖'

bad=0
for sha in $(git rev-list "$range"); do
  if grep -qiE "$AI_RE" <<<"$(git log -1 --format=%B "$sha")"; then
    echo "trailers: commit $(git rev-parse --short "$sha") has AI attribution; remove it and amend"
    bad=1
  fi
done
exit "$bad"
