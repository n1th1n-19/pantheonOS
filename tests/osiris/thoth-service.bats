#!/usr/bin/env bats
# pantheon-thoth.service is a user unit: Thoth has to reach the owner's PulseAudio, which runs as a
# user service. Each phone names its microphone and speaker in /etc/pantheon/thoth.conf.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  U="$REPO/osiris/rootfs/overlay/etc/systemd/user/pantheon-thoth.service"
}

@test "runs the daemon in the user session next to PulseAudio, only once installed" {
  grep -qx 'ExecStart=/usr/bin/thoth' "$U"
  grep -qx 'ConditionPathExists=/usr/bin/thoth' "$U"
  grep -qx 'After=pulseaudio.service' "$U"
  grep -qx 'WantedBy=default.target' "$U"
  grep -qx 'Restart=on-failure' "$U"
}

@test "is enabled for every user" {
  grep -q 'systemctl --global enable pantheon-thoth.service' "$REPO/osiris/rootfs/setup.sh"
}

@test "the F13 names its microphone and speaker for Thoth" {
  c="$REPO/devices/f13/rootfs/overlay/etc/pantheon/thoth.conf"
  grep -qx 'SOURCE=source.droid' "$c"
  grep -qx 'SINK=sink.primary-out' "$c"
}
