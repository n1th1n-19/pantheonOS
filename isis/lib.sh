#!/usr/bin/env bash
# Shared helpers for the Isis backup tools. Sourced, not run.

ISIS_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

die() {
  echo "isis: $*" >&2
  exit 1
}

note() { echo "isis: $*"; }

# toml_get FILE KEY: value of a one-line `key = "value"` or `key = 123`.
toml_get() {
  sed -nE "s/^[[:space:]]*$2[[:space:]]*=[[:space:]]*\"?([^\"#]*)\"?.*$/\1/p" "$1" | head -n1 | sed 's/[[:space:]]*$//'
}

# toml_list FILE KEY: items of a one-line `key = ["a", "b"]`, one per line.
toml_list() {
  sed -nE "s/^[[:space:]]*$2[[:space:]]*=[[:space:]]*\[(.*)\].*$/\1/p" "$1" | head -n1 |
    tr ',' '\n' | sed -E 's/^[[:space:]]*"?//; s/"?[[:space:]]*$//' | grep -v '^$' || true
}

# in_list ITEM LIST: true when ITEM is a line of LIST.
in_list() { grep -qxF -- "$1" <<<"$2"; }

# Runs a command as root on the phone. The command must not contain single quotes.
phone_su() { adb exec-out "su -c '$1'"; }

phone_prop() { adb exec-out "getprop $1" | tr -d '\r'; }

# device_file MODEL [CODENAME]: the device.toml to use; prints the path.
device_file() {
  local model="$1" codename="${2:-}" f
  if [ -n "$codename" ]; then
    f="$ISIS_ROOT/devices/$codename/device.toml"
    [ -f "$f" ] || die "no device file at devices/$codename/device.toml"
    echo "$f"
    return
  fi
  for f in "$ISIS_ROOT"/devices/*/device.toml; do
    [[ "$f" == */_template/* ]] && continue
    if [ "$(toml_get "$f" model)" = "$model" ]; then
      echo "$f"
      return
    fi
  done
  echo "$ISIS_ROOT/devices/_template/device.toml"
}

# Repository-relative path for messages and manifests.
rel() { echo "${1#"$ISIS_ROOT"/}"; }
