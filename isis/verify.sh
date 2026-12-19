#!/usr/bin/env bash
# Isis verify: re-hashes every file in a backup folder against its SHA256SUMS.
# Usage: verify.sh BACKUP_DIR
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

dir="${1:?usage: verify.sh BACKUP_DIR}"
[ -f "$dir/SHA256SUMS" ] || die "$dir has no SHA256SUMS; not an Isis backup"

count=$(wc -l <"$dir/SHA256SUMS")
if (cd "$dir" && sha256sum -c --quiet SHA256SUMS 2>&1); then
  note "all $count files OK"
else
  die "$dir does not match its SHA256SUMS (see the files listed above)"
fi
