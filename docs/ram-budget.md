# Memory budget

Target for the Galaxy F13 (3.7 GB visible). These are estimates from typical component sizes;
phase 3 replaces them with measurements.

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

## Why no desktop shell

The Phosh shell alone has been reported at 300 to 800 MB on Droidian phones. Ra replaces it with a
single full-screen app under the `cage` kiosk compositor.

## How models fit

- Model files are memory-mapped, so the kernel can drop and re-read their pages instead of
  swapping them.
- Everything else can swap to zram (compressed memory, lz4, sized at half of RAM).
- Only one large model is loaded at a time; Kronos unloads idle models and Mimir refuses a load that
  would not fit.
