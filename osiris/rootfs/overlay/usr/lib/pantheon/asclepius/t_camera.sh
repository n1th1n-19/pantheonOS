#!/bin/sh
# Camera: Horus takes a JPEG with each camera in CAMERAS (ids, as in /etc/pantheon/horus.toml).
[ -n "${CAMERAS:-}" ] || {
  echo "CAMERAS not set"
  exit 2
}
command -v horus >/dev/null || {
  echo "horus not installed"
  exit 2
}
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
for c in $CAMERAS; do
  if ! horus photo --camera "$c" --out "$tmp/$c.jpg" >/dev/null 2>&1 ||
    [ "$(od -An -tx1 -N2 "$tmp/$c.jpg" | tr -d ' ')" != ffd8 ]; then
    echo "camera $c gave no photo"
    exit 1
  fi
done
echo "cameras $CAMERAS gave photos"
