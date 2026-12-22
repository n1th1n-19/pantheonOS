# Eos: the boot splash

Eos shows the PantheonOS logo while the phone boots: five columns under a roof, on a base line, in
off-white on black. When the display is ready, the columns dip and stand again from the centre out,
and the word "pantheon" fades in. The logo then holds, with a smaller ripple every 4 seconds, until
Ra takes the screen.

## How the screen is reached

On the F13 the kernel's framebuffer cannot be drawn on: `/dev/fb0` exists, but reads and writes fail
with `No such device`, because Samsung's display driver only shows buffers that hwcomposer hands it.
So nothing of ours can draw until Android's hwcomposer service runs in the Halium container. On the
F13 that happens about 35 s after power on.

| Time from power on (F13) | On the screen |
|---|---|
| 0 to about 35 s | the bootloader's `logo.jpg` from the `up_param` partition |
| about 35 s | `pantheon-eos.service` starts `phoc` with Eos as its first client |
| until Ra starts | Eos |

The first frame Eos draws is the same picture as `eos still`, the logo without the word. Putting
that picture in `up_param` as `logo.jpg` hides the handover. Until that is done, the Samsung logo
shows for the first 35 s.

## The bootloader logo (Samsung phones)

`up_param` is a tar of JPEGs that the bootloader shows. `osiris/up-param.sh` builds a new one from
a verified Isis backup:

- `logo.jpg` becomes `eos still` at the original size;
- `booting_warning.jpg` becomes black at the original size;
- every other file stays byte for byte, in the same order, with the same GNU tar format, owner
  (`dpi`, 1000) and mode (0444), padded with zeros to the partition size;
- JPEGs are baseline, three-channel and without metadata, like Samsung's own.

```sh
cargo build --release -p eos
PANTHEON_EOS=target/release/eos osiris/up-param.sh ~/pantheon-backups/<serial>-<date>
```

It writes `AP_up_param.tar` and `AP_up_param_rollback.tar` (the backup itself) and prints the
`odin4` command for each. It never flashes. `up_param` is a bootloader partition: a wrong image
can stop the phone from booting, and only download mode with the rollback tar fixes it. Flash it
only with the owner's go-ahead, and keep the rollback tar.

To reach download mode from PantheonOS:

```sh
sudo systemctl reboot --reboot-argument=download
```

On the F13 (bootloader binary E) the new `up_param` flashed and booted on 2026-12-22. The
partition read back from the phone matched the built image byte for byte.

## Service

`pantheon-phoc.service` waits for a running hwcomposer service
(`/usr/lib/pantheon/wait-hwcomposer.sh` matches any version), then runs `phoc` with
`WLR_BACKENDS=hwcomposer,libinput` and `EGL_PLATFORM=hwcomposer`. The Wayland socket is
`/run/pantheon-display/wayland-0`; `wait-wayland.sh` holds the unit until it exists.

`pantheon-eos.service` runs `eos run` as a client of that `phoc`. Eos is a full-screen
layer-shell surface on the `Overlay` layer. It redraws only the logo's area, and only while the
logo moves; between ripples it sleeps. Ra stops it once Ra has drawn (see [ra.md](ra.md)).

On the F13, phoc uses about 65 MB and Eos 12 MB.

## Commands

```sh
eos run                         # show the splash under the running Wayland compositor
eos still OUT.ppm [W H]         # write the first frame; default 1080 2408
eos frame T OUT.ppm [W H]       # write the frame at T seconds
```

The word is a greyscale image, `crates/eos/assets/word.pgm`, rendered from Inter Medium (SIL Open
Font License 1.1) by `crates/eos/assets/word.sh`, so the phone needs no font engine.

## Not done yet

- Shutdown and charging screens.
