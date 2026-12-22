# Ra: the interface

Ra is the PantheonOS interface: one full-screen program under `phoc`. It uses Slint's software
renderer, so it never loads the phone's 32-bit EGL libraries, and it is a static binary like the
other PantheonOS programs.

## How it draws

Slint has no Wayland backend that works in a static binary: its usual backend loads the Wayland
and keyboard libraries at run time. Ra gives Slint its own platform instead:

- `smithay-client-toolkit` opens a full-screen layer-shell surface on the `Top` layer, the same
  way Eos does. Eos and, later, the lock and kill switch screens use `Overlay`, above Ra.
- Slint draws into Ra's own copy of the screen and redraws only what changed.
- Ra copies that frame into a free `wl_shm` buffer and tells `phoc` which rectangle changed.
- While an animation runs, Ra draws once per frame callback. Otherwise it sleeps until a touch
  event or the next Slint timer.
- Touch points become Slint pointer events. Only the first finger is followed until it lifts.

The font (Inter Medium, SIL Open Font License 1.1, `crates/ra/ui/Inter-LICENSE.txt`) is rendered
into the binary at build time, so the phone needs no font files.

Slint's text layout asks `fontconfig` for system fonts. Ra builds it to load `fontconfig` at run
time if present, and static musl has `dlopen` in its libc, so `osiris/tools.sh` links against an
empty `libdl.a` in `target/musl-stub`.

## On the F13

Measured with a test build under `phoc` (2026-12-22):

| What | Value |
|---|---|
| Peak memory, placeholder screen | 21.7 MB |
| Peak memory, a scrolling list of 60 rows | 32 MB |
| Full-screen redraw while scrolling | about 12.5 ms to render and 4 ms to copy |

Touch was tested with a uinput touchscreen; the panel's own touch goes through the same `libinput`
path in `phoc`.

## Commands

```sh
ra run                      # show Ra under the running Wayland compositor
ra still OUT.ppm [W H]      # write the placeholder screen; default 1080 2408
```

## Not done yet

- Starting Ra at boot. `phoc` exits when the program given to `-E` exits, so `phoc` needs its own
  unit before Eos can stop and leave the screen to Ra.
- The screens. The placeholder shows the time until the home screen design is chosen.
- Rendering A2UI surfaces ([generative-ui.md](generative-ui.md)).
