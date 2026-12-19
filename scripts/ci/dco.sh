#!/usr/bin/env bash
# Fails when a non-merge commit in RANGE lacks "Signed-off-by: <author>" (Developer Certificate of Origin).
# Usage: dco.sh <git-range>
set -euo pipefail

range="${1:?usage: dco.sh <git-range>}"

bad=0
for sha in $(git rev-list --no-merges "$range"); do
  author="$(git log -1 --format='%an <%ae>' "$sha")"
  if ! grep -qFx "Signed-off-by: $author" <<<"$(git log -1 --format=%B "$sha")"; then
    echo "dco: commit $(git rev-parse --short "$sha") is not signed off by $author (use git commit -s)"
    bad=1
  fi
done
exit "$bad"
