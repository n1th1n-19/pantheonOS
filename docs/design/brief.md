# Design brief

This is the brief for Ra (the interface) and Eos (boot animation). The design system and mockups are
made in phase 5 and approved by the maintainer before anything is built; this page only fixes what
they must achieve.

## Who looks at it

The owner of a revived phone, often on a desk or a stand, sometimes across the room. They talk to it
more than they touch it.

## What it must do

- Show, from a distance, whether the assistant is idle, listening, thinking or speaking.
- Show what the assistant is doing right now (the pipeline: heard, thinking, acting, answering).
- Show memory, temperature, battery and the loaded model without opening a menu.
- Render generated screens (see [generative-ui.md](../generative-ui.md)) so they look like part of
  the same system.
- Work on small, old screens: 720p panels, slow GPUs or none.

## Direction to start from

- The holographic HUD language from the Friday project's mockups: rings, a knotted core, a waveform
  while listening.
- Default theme "temple": gold on black. Dark is the default because the phone often sits in a room
  as an always-on device; a light theme ships too and must pass the same contrast checks.
- Eos: dawn rising over a row of columns, then the logo. Shutdown is the same scene at dusk.

## Screens

Lock (PIN), home (assistant core and status), chat, voice, camera, model store, API setup (token and
QR code), cluster, system (Wi-Fi, Bluetooth, battery, storage, memory, audit log), settings, Gaia
setup, kill switch.

## Themes

`themes/<name>/theme.toml` holds tokens (colour, type, motion, spacing), wallpaper, sounds and the
Eos frames. Ra and Eos read the same theme, so boot and interface always match.

## Not decided yet

Typefaces, motion values, iconography and the logo. These are chosen with the maintainer in phase 5.
