#!/usr/bin/env bats
# pantheon-hermes.service runs Hermes, the token-checking gateway in front of Athena. It listens
# on 127.0.0.1 until the owner sets LISTEN in /etc/pantheon/hermes.conf, and reads its tokens
# from a root-only file that systemd hands over as a credential.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  O="$REPO/osiris/rootfs/overlay"
  U="$O/etc/systemd/system/pantheon-hermes.service"
}

@test "listens on 127.0.0.1 unless hermes.conf says otherwise" {
  grep -qx 'Environment=LISTEN=127.0.0.1:8081' "$U"
  grep -qx 'EnvironmentFile=-/etc/pantheon/hermes.conf' "$U"
  # shellcheck disable=SC2016 # systemd expands ${LISTEN}, not the shell
  grep -qx 'ExecStart=/usr/bin/hermes serve --listen ${LISTEN}' "$U"
}

@test "tokens come from a root-only file as a credential, to an unprivileged user" {
  grep -qx 'LoadCredential=tokens:/etc/pantheon/hermes-tokens' "$U"
  grep -qx 'DynamicUser=yes' "$U"
  grep -qx 'f /etc/pantheon/hermes-tokens 0600 root root -' "$O/usr/lib/tmpfiles.d/pantheon-hermes.conf"
}

@test "starts after Athena, only when Hermes is installed, and is enabled" {
  grep -qx 'After=pantheon-athena.service' "$U"
  grep -qx 'ConditionPathExists=/usr/bin/hermes' "$U"
  grep -q 'pantheon-hermes.service' "$REPO/osiris/rootfs/setup.sh"
}
