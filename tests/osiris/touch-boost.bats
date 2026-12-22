#!/usr/bin/env bats
# pantheon-touch-boost.service runs Thor's touch boost: while the screen is touched it raises the
# CPU and GPU clocks named in /etc/pantheon/touch-boost.conf, which each phone ships in devices/.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  U="$REPO/osiris/rootfs/overlay/etc/systemd/system/pantheon-touch-boost.service"
}

@test "runs thor boost, only when Thor and a phone's boost settings are installed" {
  grep -qx 'ExecStart=/usr/bin/thor boost' "$U"
  grep -qx 'ConditionPathExists=/usr/bin/thor' "$U"
  grep -qx 'ConditionPathExists=/etc/pantheon/touch-boost.conf' "$U"
}

@test "comes back if the touchscreen goes away, and is enabled" {
  grep -qx 'Restart=on-failure' "$U"
  grep -qx 'WantedBy=multi-user.target' "$U"
  grep -q 'pantheon-touch-boost.service' "$REPO/osiris/rootfs/setup.sh"
}

@test "the F13 boosts both CPU clusters and the GPU on its touchscreen" {
  c="$REPO/devices/f13/rootfs/overlay/etc/pantheon/touch-boost.conf"
  grep -qx 'DEVICE=sec_touchscreen' "$c"
  grep -qx 'BOOST=/sys/devices/system/cpu/cpufreq/policy0/scaling_min_freq 1300000' "$c"
  grep -qx 'BOOST=/sys/devices/system/cpu/cpufreq/policy4/scaling_min_freq 1300000' "$c"
  grep -qx 'BOOST=/sys/devices/platform/11500000.mali/dvfs_min_lock 598000' "$c"
}
