# Memory budget

Target for the Galaxy F13 (3.7 GB visible). The table is the estimate from typical component sizes;
the measurement from phase 3 follows it.

| Part | Memory |
|---|---|
| Kernel and buffers | about 120 MB |
| systemd, journald, udev, D-Bus, NetworkManager, SSH | about 60 MB |
| Halium container and service managers | about 30 MB |
| Vendor services at idle (audio, display, allocator) | about 70 MB |
| cage, PulseAudio, Bluetooth bridge | about 50 MB |
| Ra interface (software rendering) | 40 to 80 MB |
| Odin, Kronos, Thor, Zeus, Hermes, Mimir, Anubis, Saga | about 30 MB |
| Thoth at idle (wake phrase and voice activity) | about 30 MB |
| **Idle total** | **about 430 to 470 MB** |
| Camera service, only while the camera is used | 40 to 80 MB more |
| **Left for models** | **about 3.0 GB** |

Under stock Android with the same AI stack in a chroot, about 1.9 GB was available.

## Measured on the F13 (2026-12-21)

Phase 3 image, 30 minutes after boot, nobody logged in to the screen, no compositor running,
Wi-Fi connected, the camera service idle in the container. Asclepius's memory test reports
`MemTotal - MemAvailable`:

| | Memory |
|---|---|
| Used | 585 MiB |
| Available | 3107 MiB of 3692 MiB |

That is about 115 MiB over the estimate, before Ra and the AI services exist. From `/proc/meminfo`
and `ps`:

| Part | Memory |
|---|---|
| Kernel slab | 186 MiB (122 MiB of it cannot be reclaimed) |
| Kernel stacks, page tables, vmalloc | about 73 MiB |
| Private memory of all processes | 130 MiB |
| The rest (driver memory `/proc/meminfo` does not itemise) | about 195 MiB |

The rest is close to the contiguous memory area (CMA) the kernel reserves for drivers: 268 MiB,
of which 0.25 MiB was free. The slab is spread over many caches (the largest, `kmalloc-128`, is
14 MiB), so it is not one leak.

The largest processes by resident size are `systemd-journald` (46 MiB), then Android services
of 14 to 19 MiB each: `minimediaservice`, `rild`, `mediaextractor`, `camera_service`, the camera
provider. Most of that is shared libraries. Stopping eleven services the appliance does not use
(`ril-daemon`, `gpsd`, `sec_gnss_service`, the DRM and CAS HALs, `mediaextractor`, `statsd`,
`incidentd`, `traced`, `traced_probes`) freed 20 MiB, and every Asclepius test still passed. That
is too little to be worth a boot-time change for now.

## Why no desktop shell

The Phosh shell alone has been reported at 300 to 800 MB on Droidian phones. Ra replaces it with a
single full-screen app under the `cage` kiosk compositor.

## How models fit

- Model files are memory-mapped, so the kernel can drop and re-read their pages instead of
  swapping them.
- Everything else can swap to zram (compressed memory, lz4, sized at half of RAM).
- Only one large model is loaded at a time; Kronos unloads idle models and Mimir refuses a load that
  would not fit.
