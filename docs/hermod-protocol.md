# hermod protocol

[hermod](https://github.com/n1th1n-19/hermod) is the PC companion tool, kept in its own repository.
Its commands mirror `adb` (`hermod shell`, `hermod push`, `hermod logcat`, `hermod reboot download`)
and add PantheonOS commands (`hermod models`, `hermod status`, `hermod apis`). This page is the
contract between the two repositories. It is filled in during phase 2; the values below are the
plan.

| Item | Value |
|---|---|
| Link | USB network gadget through configfs: NCM where the kernel builds it, RNDIS otherwise (the F13 uses RNDIS); Wi-Fi when the user enables it |
| Phone address on USB | `172.16.42.1` |
| Transport | SSH, key authentication only |
| Discovery | USB link first, then mDNS service `_pantheon._tcp` on the home network |
| Pairing | `hermod pair` sends the PC's public key; the phone shows it and asks for the PIN |
| Version check | `pantheon-version` on the phone prints the protocol version; hermod refuses versions it does not know |
| Service names | Odin unit names, listed by `hermod service list` |

## Before PantheonOS is installed

Until the phone runs PantheonOS, Isis and the other tools use `adb`. Download mode keeps working
after the switch, because it lives in the bootloader, so `odin4` flashing is the same before and
after.
