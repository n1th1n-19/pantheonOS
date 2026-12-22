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
- Ra copies the rows that changed into a free `wl_shm` buffer and tells `phoc` which rectangle
  changed. Ra uses two buffers, so each buffer also catches up on the rows drawn while it was on
  screen (`Stale`).
- After each commit Ra waits for `phoc`'s frame callback before it draws again, so it never
  commits faster than the panel shows. With nothing to draw it sleeps until a touch event or the
  next Slint timer.
- Touch points become Slint pointer events. Only the first finger is followed until it lifts.
- A moving finger is resampled once per frame (`Resample`): the pointer goes to where the finger
  was 5 ms before the frame, blended from the two nearest touch samples. The touchscreen reports
  120 times a second and frames come every 11 to 20 ms, so without this a frame gets one, two or
  three samples and a drag moves in uneven steps. Android does the same.

The font (Inter Medium, SIL Open Font License 1.1, `crates/ra/ui/Inter-LICENSE.txt`) is embedded
whole and drawn at run time, so any size and any character in the font works, and the phone needs
no font files.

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

Touch works with the panel's own touchscreen (Himax, through `libinput` in `phoc`): each tap
shows at once.

Dragging a slider (2026-12-22, measured on the phone):

| What | Value |
|---|---|
| Touch event to Ra | about 2 ms, 120 events a second |
| Ra's work per frame | 1 to 4 ms after the frame callback |
| Frames | about 60 a second, the panel's rate |

Copying the whole frame took 4 to 13 ms and made drags miss frames; copying only the changed rows
fixed it. At the lowest clocks a drag still felt slow; Thor's touch boost raises them while the
screen is touched ([thor.md](thor.md)).

## At boot

`phoc` exits when the program given to `-E` exits, so it runs on its own in
`pantheon-phoc.service`, and Eos and Ra are its clients (`BindsTo=`, so they stop with it).

`pantheon-ra.service` is `Type=notify`: Ra tells systemd it is ready once its first frame is
committed. Then `hand-over.sh` stops Eos, but not before Eos has been on screen for 3 seconds
(`PANTHEON_SPLASH_SECONDS`), so the logo animation is never cut short. Ra is on the `Top` layer,
under Eos, so the screen goes straight from the splash to Ra.

On the F13 (2026-12-22): phoc and Eos start at 37.7 s after power on; Eos stops and Ra takes the
screen at 40.8 s.

## Screenshots lag one commit

On the F13, `grim` under `phoc` on the hwcomposer backend returns the screen as it was one commit
earlier: after Eos stops it still shows the logo, and after a tap the old count. The panel itself
is up to date (checked by looking at it). Do not judge Ra from a single `grim` screenshot taken
right after a change.

## Commands

```sh
ra run [SURFACE.jsonl]                    # show Ra under the running Wayland compositor
ra still OUT.ppm [W H] [SURFACE.jsonl]    # write one frame; default 1080 2408
```

## Surfaces

Ra draws A2UI surfaces ([generative-ui.md](generative-ui.md)) with the `a2ui` crate. It takes
them from a file of A2UI messages, one per line, and from programs over a socket (below). It shows
the last surface created:

```sh
ra run crates/ra/examples/today.jsonl
```

A surface becomes blocks (a card or plain) of rows of widgets, because Slint has no recursive
components. When only values change, Ra updates the widgets in place, so a drag in progress is not
broken by a redraw.

- Check boxes and sliders change the surface's data model at once.
- A button sends its A2UI action message to the program that made the surface. For a surface from
  the file, Ra prints it on stdout. Ra does nothing else with it: the program decides what the
  button does, usually by sending new data.
- Tapping a text field opens the on-screen keyboard at the bottom of the screen. Each key
  changes the surface's data model at once, so the program sees the text in its next button
  action. Typing always adds at the end; there is no cursor to move. `123` switches to digits
  and symbols, and `Done` closes the keyboard.

## The socket

Ra listens on `$RA_SOCKET` (`/run/ra/ra.sock` on the phone, set by `pantheon-ra.service`), or on
`$XDG_RUNTIME_DIR/ra.sock`. The socket is mode 0660, owned by root and the `video` group: on Linux
that group already means "may use the display", and anything that can draw on the screen can draw
buttons the user trusts. Without a `video` group it is mode 0600, root only. Apis `ui.render` will
be the way for everything else.

- A program connects and writes A2UI messages, one JSON object per line, up to the `a2ui` message
  size limit.
- A line Ra cannot apply gets a reply on the same connection: `{"error": "..."}`.
- A program can update or delete only the surfaces it created. Using another program's surface ID
  gets the error `surface <id> belongs to another program`.
- Button actions go back on the connection of the program that owns the surface.
- When a program hangs up, its surfaces are deleted, so a crashed program leaves nothing on screen.

Example: `crates/ra/examples/today.jsonl` sent over the socket shows the Today card, and
`crates/ra/examples/name.jsonl` shows a text field whose Save button carries the typed name. The program
answers `clearDone` with an `updateDataModel` for `/todo` that keeps only the items not done.

## Not done yet

- The screens. With no surface, Ra shows the time until the home screen design is chosen.
- Apis `ui.render`, and surfaces from the assistant (Thoth).
