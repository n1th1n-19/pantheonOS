#!/usr/bin/env bats
# pantheon-apis.service runs Apis, the system API, on the Unix socket /run/apis/apis.sock. It runs
# as an unprivileged user: the first methods only read /proc, /sys and the model folder.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  U="$REPO/osiris/rootfs/overlay/etc/systemd/system/pantheon-apis.service"
}

@test "serves on the socket in its runtime folder" {
  grep -qx 'ExecStart=/usr/bin/apis serve --socket /run/apis/apis.sock' "$U"
  grep -qx 'RuntimeDirectory=apis' "$U"
  # other users reach the socket through the folder
  grep -qx 'RuntimeDirectoryMode=0755' "$U"
}

@test "runs as an unprivileged user" {
  grep -qx 'DynamicUser=yes' "$U"
}

@test "starts only when Apis is installed, and is enabled" {
  grep -qx 'ConditionPathExists=/usr/bin/apis' "$U"
  grep -qx 'WantedBy=multi-user.target' "$U"
  grep -q 'pantheon-apis.service' "$REPO/osiris/rootfs/setup.sh"
}
