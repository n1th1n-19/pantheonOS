#!/usr/bin/env bats
# osiris/rootfs.sh builds rootfs.img with debos in a container. Dry runs check the inputs and print
# every step; the image itself is checked when ROOTFS_IMG points at a built one.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  echo "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAITestKeyOnlyForTests owner@pc" >"$TMP/key.pub"
}

teardown() { rm -rf "$TMP"; }

@test "dry run uses the pinned debos image and recipe" {
  run "$REPO/osiris/rootfs.sh" --ssh-key "$TMP/key.pub" --out "$TMP/out" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"godebos/debos@sha256:3093b6c120fed1db2881ebffd3355ae4240cf4d7c6d387ba44553c9cc0621784"* ]]
  [[ "$output" == *"pantheon.yaml"* ]]
  [[ "$output" == *"/dev/kvm"* ]]
}

@test "refuses a missing key" {
  run "$REPO/osiris/rootfs.sh" --ssh-key "$TMP/none.pub" --out "$TMP/out" --dry-run
  [ "$status" -ne 0 ]
}

@test "refuses a private key" {
  printf -- '-----BEGIN OPENSSH PRIVATE KEY-----\nabc\n' >"$TMP/id"
  run "$REPO/osiris/rootfs.sh" --ssh-key "$TMP/id" --out "$TMP/out" --dry-run
  [ "$status" -ne 0 ]
  [[ "$output" == *"public key"* ]]
}

@test "requires --ssh-key" {
  run "$REPO/osiris/rootfs.sh" --out "$TMP/out" --dry-run
  [ "$status" -eq 2 ]
}

@test "a built image has the hostname, the key, the SSH policy and the Halium adaptation" {
  [ -n "${ROOTFS_IMG:-}" ] || skip "set ROOTFS_IMG to a built rootfs.img"
  [ "$(debugfs -R 'cat /etc/hostname' "$ROOTFS_IMG" 2>/dev/null)" = pantheon ]
  debugfs -R 'cat /home/pantheon/.ssh/authorized_keys' "$ROOTFS_IMG" 2>/dev/null | grep -q '^ssh-'
  debugfs -R 'cat /etc/ssh/sshd_config.d/10-pantheon.conf' "$ROOTFS_IMG" 2>/dev/null | grep -q 'PasswordAuthentication no'
  debugfs -R 'cat /var/lib/dpkg/status' "$ROOTFS_IMG" 2>/dev/null | grep -q '^Package: halium-wrappers$'
  debugfs -R 'stat /etc/systemd/system/multi-user.target.wants/pantheon-usb-net.service' "$ROOTFS_IMG" 2>/dev/null | grep -q Inode
}

@test "dry run with --device adds that phone's rootfs files" {
  run "$REPO/osiris/rootfs.sh" --ssh-key "$TMP/key.pub" --out "$TMP/out" --device f13 --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"devices/f13/rootfs"* ]]
}

@test "refuses a device without a folder" {
  run "$REPO/osiris/rootfs.sh" --ssh-key "$TMP/key.pub" --out "$TMP/out" --device nosuchphone --dry-run
  [ "$status" -eq 1 ]
  [[ "$output" == *"nosuchphone"* ]]
}

@test "the recipe installs Wi-Fi, the APEX mounter's unzip and ping" {
  for p in wpasupplicant unzip iputils-ping; do grep -qx "      - $p" "$REPO/osiris/rootfs/pantheon.yaml"; done
}

@test "dry run with --debs names the folder of local packages" {
  mkdir -p "$TMP/debs" && touch "$TMP/debs/libhybris_1_armhf.deb"
  run "$REPO/osiris/rootfs.sh" --ssh-key "$TMP/key.pub" --out "$TMP/out" --debs "$TMP/debs" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"local packages $TMP/debs"* ]]
}

@test "refuses a --debs folder without .deb files" {
  mkdir -p "$TMP/debs"
  run "$REPO/osiris/rootfs.sh" --ssh-key "$TMP/key.pub" --out "$TMP/out" --debs "$TMP/debs" --dry-run
  [ "$status" -eq 1 ]
  [[ "$output" == *".deb"* ]]
}

@test "the recipe installs the local packages after the archive ones" {
  y="$REPO/osiris/rootfs/pantheon.yaml"
  grep -q "source: debs" "$y"
  grep -q "script: local-debs.sh" "$y"
}

@test "a short press of the power key does nothing and a long press powers off" {
  # logind's default powers off on a short press, which a phone gets by accident all the time
  conf="$REPO/osiris/rootfs/overlay/etc/systemd/logind.conf.d/50-pantheon-power-key.conf"
  grep -qx "HandlePowerKey=ignore" "$conf"
  grep -qx "HandlePowerKeyLongPress=poweroff" "$conf"
}

@test "the recipe's setup scripts are executable, with and without --device" {
  mkdir -p "$TMP/bin"
  printf "#!/bin/sh\n: >\"\$3\"\n" >"$TMP/bin/curl"
  printf '#!/bin/sh\nexit 0\n' >"$TMP/bin/sha256sum"
  # fake podman: fail like debos's Verify stage when a script the recipe runs is not executable
  cat >"$TMP/bin/podman" <<'FAKE'
#!/bin/sh
for a; do case "$a" in *:/recipes) r="${a%:/recipes}" ;; esac; done
for s in setup.sh device/setup.sh local-debs.sh; do [ -x "$r/$s" ] || { echo "not executable: $s"; exit 1; }; done
FAKE
  chmod +x "$TMP/bin/"*
  PATH="$TMP/bin:$PATH" run "$REPO/osiris/rootfs.sh" --ssh-key "$TMP/key.pub" --out "$TMP/out"
  [ "$status" -eq 0 ]
  PATH="$TMP/bin:$PATH" run "$REPO/osiris/rootfs.sh" --ssh-key "$TMP/key.pub" --out "$TMP/out" --device f13
  [ "$status" -eq 0 ]
}

@test "the owner can use the sound devices and their user services start at boot" {
  s="$REPO/osiris/rootfs/setup.sh"
  grep -qE -- "--groups [a-z,]*audio[a-z,]* pantheon" "$s"
  grep -q "/var/lib/systemd/linger/pantheon" "$s"
}

@test "the recipe installs BlueZ, the Linux side of bluebinder" {
  grep -qx "      - bluez" "$REPO/osiris/rootfs/pantheon.yaml"
}

@test "bluebinder starts after the APEX payloads are mounted" {
  # its waitforservice loads Android's libc through libhybris and aborts without the payloads
  c="$REPO/osiris/rootfs/overlay/etc/systemd/system/bluebinder.service.d/10-pantheon-apex.conf"
  grep -qx "After=pantheon-apex.service" "$c"
  grep -qx "Wants=pantheon-apex.service" "$c"
}

@test "the recipe installs the GStreamer tools and plugins the droid camera source needs" {
  # droidcamsrc's preview pipeline uses appsrc, videoconvert and appsink; jpegenc saves stills
  for p in gstreamer1.0-tools gstreamer1.0-plugins-base gstreamer1.0-plugins-good; do
    grep -qx "      - $p" "$REPO/osiris/rootfs/pantheon.yaml"
  done
}

@test "the video group may use hwbinder and ion, which droid camera clients need" {
  # without hwbinder droidmedia aborts while GStreamer scans the plugin; without ion the client
  # crashes mapping the first frame. The container has its own /dev, so Android is unaffected.
  r="$REPO/osiris/rootfs/overlay/etc/udev/rules.d/70-pantheon-camera.rules"
  grep -qx 'KERNEL=="hwbinder", GROUP="video", MODE="0660"' "$r"
  grep -qx 'KERNEL=="ion", GROUP="video", MODE="0660"' "$r"
}

@test "the owner is in the video group, so camera clients run without root" {
  grep -q -- "--groups sudo,audio,video pantheon" "$REPO/osiris/rootfs/setup.sh"
}

@test "Asclepius is executable and on PATH as asclepius" {
  s="$REPO/osiris/rootfs/setup.sh"
  grep -q 'chmod 755 /usr/lib/pantheon/asclepius/\*.sh' "$s"
  grep -q 'ln -sf /usr/lib/pantheon/asclepius/asclepius.sh /usr/bin/asclepius' "$s"
}

@test "the recipe installs curl, which mimir pull downloads models with" {
  grep -qx "      - curl" "$REPO/osiris/rootfs/pantheon.yaml"
}

@test "lxc-net is masked: the Android container uses the host network and kernels lack bridges" {
  grep -qx 'systemctl mask lxc-net.service' "$REPO/osiris/rootfs/setup.sh"
}

@test "the recipe installs bzip2, which mimir pull unpacks voice models with" {
  grep -qx "      - bzip2" "$REPO/osiris/rootfs/pantheon.yaml"
}
