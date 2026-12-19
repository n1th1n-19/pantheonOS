# Architecture

PantheonOS replaces Android's user space with Debian and keeps only the parts of Android that drive
the hardware. Models get the memory Android used to take.

## Layers

```text
Samsung bootloader (never modified)
└─ boot.img
   ├─ Atlas kernel: the phone's 4.19 kernel + Halium config + dotprod exposed
   └─ initramfs: Eos boot animation, Anubis unlock
      └─ Debian 13, arm64 with armhf multiarch, on the userdata partition
         ├─ Hephaestus: Halium container (Android 13/14 system image, stock /vendor)
         │    vendor services: hwcomposer, gralloc, audio, bluetooth, camera
         ├─ armhf bridges (the only processes that load vendor libraries)
         │    cage + hwcomposer wlroots (display), PulseAudio droid module (Apollo),
         │    bluebinder (Janus), droidmedia + gst-droid (Horus)
         ├─ arm64 services (never load vendor libraries)
         │    Ra UI, Odin, Kronos, Thor, Zeus, Mimir, Athena, Thoth, Hermes, Anubis, Saga, Apis
         └─ Nemesis: kill-switch daemon reading the volume keys directly
```

## Why the split between armhf and arm64

Some phones, including the Galaxy F13, ship 32-bit-only vendor libraries. A 64-bit process cannot
load a 32-bit library. Every process that talks to the display, audio or camera drivers is therefore
built for armhf. Everything else, including the language models, runs as arm64 and talks to those
bridges over Wayland, PulseAudio, D-Bus or HTTP. Phones with 64-bit vendor libraries use arm64 for
the bridges too.

## Rules that keep it portable

- Shared code never checks which phone it runs on. Differences live in `devices/<codename>/` and
  ship as a `loki-<vendor>-<codename>` package.
- Vendor firmware is never redistributed. PantheonOS uses the copy on the phone's own `vendor`
  partition.
- Network services bind to `127.0.0.1`, except Hermes (the API gateway) and SSH on the USB link.

## Where the AI sits

- **Athena** runs language models with `llama-server`.
- **Thoth** runs voice: wake phrase, speech to text, text to speech, speaker check.
- **Zeus** holds the tools that control the phone. Only the local assistant can call them. See
  [zeus.md](zeus.md).
- **Apis** is the system API that apps, plugins and Zeus all use. See [apis.md](apis.md).
- **Ra** draws the interface, including generated screens. See
  [generative-ui.md](generative-ui.md).

See [names.md](names.md) for every component, [tech-stack.md](tech-stack.md) for the libraries and
[roadmap.md](roadmap.md) for the build order.
