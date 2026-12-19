#!/usr/bin/env bash
# Reports which development tools are installed and how to get the missing ones.
set -uo pipefail

missing=0
check() {
  local tool="$1" hint="$2"
  if command -v "$tool" >/dev/null 2>&1; then
    printf 'ok       %s\n' "$tool"
  else
    printf 'missing  %s  (%s)\n' "$tool" "$hint"
    missing=1
  fi
}

check git "your package manager"
check bats "npm i -g bats"
check shellcheck "pip install --user shellcheck-py"
check shfmt "pip install --user shfmt-py"
check actionlint "pip install --user actionlint-py"
check markdownlint-cli2 "npm i -g markdownlint-cli2"
check typos "pip install --user typos"
check lychee "optional: cargo install lychee"
check adb "Android platform-tools, for Isis on stock Android"
check odin4 "github.com/Llucs/odin4, for flashing Samsung phones"
check sha256sum "coreutils"

exit "$missing"
