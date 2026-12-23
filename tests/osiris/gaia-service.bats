#!/usr/bin/env bats
# pantheon-gaia.service runs first-run setup on Ra once per owner. It is a user unit because Gaia
# writes the owner's settings and restarts the owner's Thoth.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  U="$REPO/osiris/rootfs/overlay/etc/systemd/user/pantheon-gaia.service"
}

@test "runs setup in the user session until the owner finishes it" {
  grep -qx 'ExecStart=/usr/bin/gaia setup' "$U"
  grep -qx 'ConditionPathExists=/usr/bin/gaia' "$U"
  grep -qx 'ConditionPathExists=!%h/.config/pantheon/setup-done' "$U"
  grep -qx 'WantedBy=default.target' "$U"
}

@test "waits for Ra by trying again when its socket is not up yet" {
  grep -qx 'Restart=on-failure' "$U"
  grep -qx 'RestartSec=5' "$U"
}

@test "is enabled for every user" {
  grep -qE 'systemctl --global enable .*pantheon-gaia.service' "$REPO/osiris/rootfs/setup.sh"
}
