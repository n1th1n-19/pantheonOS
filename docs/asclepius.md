# Asclepius: hardware self-test

Asclepius tests each part of a running phone and prints one line per part. Porters attach its
output to a device pull request; owners can run it on a second-hand phone.

```sh
asclepius            # as the owner, not root: the camera and audio tests need the owner's session
```

On the F13 (2026-12-21), with the phone idle, it took 12 s:

```text
Asclepius on pantheon, kernel 4.19.198-atlas+, 2026-12-21T11:22Z
PASS  audio  1 kHz at 0.1567 of full scale, 700 + 1500 Hz at 0.0003
PASS  bluetooth  BC:F7:30:D0:CA:23 (public)
PASS  camera  cameras 0 1 gave photos
PASS  charging  100 %, Not charging, capped at 80 %
PASS  display  vendor.hwcomposer-2-2 running, backlight panel
PASS  memory  585 MiB used, 3107 MiB available of 3692 MiB
PASS  touch  sec_touchscreen found
PASS  wifi  wlan0 connected
```

It exits 1 when a part fails.

## Parts

Each part is a script, `/usr/lib/pantheon/asclepius/t_<part>.sh`. It prints one line and exits 0
(pass), 1 (fail) or 2 (skip: the phone does not configure it). Each part gets 60 s.

| Part | Passes when | Does not check |
|---|---|---|
| audio | a 1 kHz tone played on `AUDIO_SINK` is recorded by `AUDIO_SOURCE` at more than 1 % of full scale and 10 times the level at 700 Hz and 1500 Hz | loudness, the earpiece, headsets |
| bluetooth | BlueZ has a controller with a public address (a random one means the phone's own address was not read) | pairing |
| camera | `horus photo` saves a JPEG from each camera in `CAMERAS` | image quality, orientation |
| charging | the battery reports its level and the knob in `charge-limit.conf` holds the cap | charging speed |
| display | a backlight exists and the vendor hwcomposer service runs | that a picture shows |
| memory | always; reports used and available memory | |
| touch | an input device named `TOUCH_NAME` exists | that touches arrive |
| wifi | `WIFI_IFACE` (default `wlan0`) is connected | speed |

The audio test beeps for 1.5 s. The camera test skips when Horus is not installed.

## A phone's values

`/etc/pantheon/asclepius.conf` comes from the phone's rootfs overlay
(`devices/<codename>/rootfs/overlay/etc/pantheon/asclepius.conf`):

```sh
TOUCH_NAME=sec_touchscreen   # N: Name= in /proc/bus/input/devices
WIFI_IFACE=wlan0
AUDIO_SINK=sink.primary-out  # pactl list short sinks
AUDIO_SOURCE=source.droid    # pactl list short sources
CAMERAS="0 1"                # ids as in /etc/pantheon/horus.toml
```

A phone that needs a test of its own adds a `t_<part>.sh` to
`devices/<codename>/rootfs/overlay/usr/lib/pantheon/asclepius/`; the runner picks up every
executable `t_*.sh` there.
