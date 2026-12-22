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

## At boot

`phoc` exits when the program given to `-E` exits, so it runs on its own in
`pantheon-phoc.service`, and Eos and Ra are its clients (`BindsTo=`, so they stop with it).

`pantheon-ra.service` is `Type=notify`: Ra tells systemd it is ready once its first frame is
committed. Then `hand-over.sh` stops Eos, but not before Eos has been on screen for 3 seconds
(`PANTHEON_SPLASH_SECONDS`), so the logo animation is never cut short. Ra is on the `Top` layer,
under Eos, so the screen goes straight from the splash to Ra.

On the F13 (2026-12-22): phoc and Eos start at 37.7 s after power on; Eos stops and Ra takes the
screen at 40.8 s.

## The hwcomposer backend shows each commit one frame late

On the F13, `phoc` on the hwcomposer backend puts a surface's commit on the screen only when the
next commit arrives. Eos hides this because it commits on every frame while it moves. A screen that
changes once, like Ra after a tap, would stay one change behind. So Ra asks for a frame callback
with every commit, and when it arrives and nothing is animating, commits the same buffer once more
with one pixel of damage.

## Commands

```sh
ra run                      # show Ra under the running Wayland compositor
ra still OUT.ppm [W H]      # write the placeholder screen; default 1080 2408
```

## Not done yet

- The screens. The placeholder shows the time until the home screen design is chosen.
- Rendering A2UI surfaces ([generative-ui.md](generative-ui.md)).
