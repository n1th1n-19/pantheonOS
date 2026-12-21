#!/usr/bin/env bats
# pantheon-athena.service runs llama-server (Athena) in router mode: it listens on 127.0.0.1 only,
# finds models in /userdata/pantheon/models, loads one at a time on the first request, and unloads
# it after five idle minutes.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  U="$REPO/osiris/rootfs/overlay/etc/systemd/system/pantheon-athena.service"
}

exec_start() { sed -n 's/^ExecStart=//p' "$U"; }

@test "listens on 127.0.0.1 only" {
  [[ "$(exec_start)" == *"--host 127.0.0.1 --port 8080"* ]]
}

@test "router mode over the models folder, one model at a time, unloaded when idle" {
  [[ "$(exec_start)" == *"--models-dir /userdata/pantheon/models"* ]]
  [[ "$(exec_start)" == *"--models-max 1"* ]]
  [[ "$(exec_start)" == *"--sleep-idle-seconds 300"* ]]
}

@test "q8_0 KV cache with flash attention, as Mimir's fit check assumes" {
  [[ "$(exec_start)" == *"-ctk q8_0 -ctv q8_0 -fa on"* ]]
}

@test "runs as an unprivileged dynamic user and only when Athena is installed" {
  grep -qx 'DynamicUser=yes' "$U"
  grep -qx 'ConditionPathExists=/usr/lib/pantheon/athena/llama-server' "$U"
  grep -qx 'RequiresMountsFor=/userdata' "$U"
  # llama-server's router needs a home for its cache ("Failed to determine HF cache directory")
  grep -qx 'StateDirectory=athena' "$U"
  grep -qx 'Environment=HOME=/var/lib/athena' "$U"
}

@test "the models folder exists at boot and the service is enabled" {
  grep -qx 'd /userdata/pantheon/models 0755 root root -' "$REPO/osiris/rootfs/overlay/usr/lib/tmpfiles.d/pantheon-models.conf"
  grep -q 'pantheon-athena.service' "$REPO/osiris/rootfs/setup.sh"
}

@test "uses the thread count Metis measured, or llama.cpp's own choice before that" {
  grep -qx 'Environment=THREADS=-1' "$U"
  grep -qx 'EnvironmentFile=-/etc/pantheon/athena.conf' "$U"
  # shellcheck disable=SC2016 # systemd expands ${THREADS}, not the shell
  [[ "$(exec_start)" == *' -t ${THREADS} '* ]]
}
