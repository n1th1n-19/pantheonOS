# Thor: power

Thor looks after power, battery and temperature. Two parts exist so far.

## Charge cap

`pantheon-charge-limit.service` stops charging at 80 % so a phone that stays plugged in does not
wear out its battery. See [phase-3.md](phase-3.md).

## Touch boost

Android's power HAL raises the CPU and GPU clocks as soon as the screen is touched. Under Halium
nothing does that, so on the F13 a drag in Ra started with both CPU clusters at 130 MHz and the
Mali GPU off, and felt slow. `thor boost` does what the power HAL did:

- It reads the touchscreen's input device directly, so it works for any program on screen.
- On the first touch event it saves each file named in `/etc/pantheon/touch-boost.conf` and writes
  the boost value.
- 500 ms after the last touch event (`HOLD_MS`) it writes the saved values back. It also writes
  them back when it stops or the touchscreen goes away.

`pantheon-touch-boost.service` runs it at boot, only on phones that ship a `touch-boost.conf`:

```sh
# devices/<codename>/rootfs/overlay/etc/pantheon/touch-boost.conf
DEVICE=sec_touchscreen          # name in /sys/class/input/event*/device/name
HOLD_MS=500
BOOST=/sys/devices/system/cpu/cpufreq/policy0/scaling_min_freq 1300000
BOOST=/sys/devices/platform/11500000.mali/dvfs_min_lock 598000
```

On the F13 (2026-12-22): a tap raises both clusters to at least 1.3 GHz and the GPU to at least
598 MHz, and the clocks fall back about 0.6 s after the finger lifts. With the boost, slider drags
in Ra went from slow to smooth. Writing `0` or `-1` to `dvfs_min_lock` releases the GPU lock.
