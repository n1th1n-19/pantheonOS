#!/usr/bin/env bats
# devices/f13/kernel/pantheon.config: PantheonOS's kernel options on top of the Halium fragments.

setup() {
  CONF="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)/devices/f13/kernel/pantheon.config"
}

@test "the Linux Bluetooth stack is on, so bluebinder can open /dev/vhci and /dev/rfkill" {
  # without CONFIG_BT the merge drops the fragments' BT_HCIVHCI, BT_RFCOMM and BT_HIDP
  grep -qx "CONFIG_BT=y" "$CONF"
  grep -qx "CONFIG_RFKILL=y" "$CONF"
}

@test "a built kernel config has the Bluetooth options bluebinder needs" {
  [ -n "${ATLAS_CONFIG:-}" ] || skip "set ATLAS_CONFIG to a built .config"
  for o in BT BT_HCIVHCI BT_RFCOMM RFKILL; do grep -qx "CONFIG_$o=y" "$ATLAS_CONFIG"; done
}

@test "the kernel leaves out its 3.4 MB header archive, so the boot image fits its 44 MiB partition" {
  # the bootloader takes only an uncompressed kernel; Bluetooth pushed the image 126 KB over
  grep -qx "CONFIG_IKHEADERS=n" "$CONF"
}

@test "a patch restores the HCI socket code Samsung commented out, which crashed at the first Bluetooth socket" {
  # Samsung's hci_sock_create returns 0 without a socket; bt_sock_create then hits BUG_ON(!sk)
  p="$(dirname "$CONF")/patches/0002-bluetooth-restore-upstream-hci-sock.patch"
  grep -q "^+++ b/net/bluetooth/hci_sock.c" "$p"
  # Samsung wrapped the body of hci_sock_create in /* */; the patch removes both markers
  grep -A3 -xF " static int hci_sock_create(struct net *net, struct socket *sock, int protocol," "$p" | grep -qxF -- "-    /*"
  grep -A1 -xF " 	bt_sock_link(&hci_sk_list, sk);" "$p" | grep -qxF -- "-    */"
}
