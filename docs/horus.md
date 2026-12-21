# Horus: camera and vision

Horus is the phone's eye. This first part is the camera service: it lists the cameras and takes
upright photos. Vision (describe a scene, read text, QR codes) builds on it once Athena runs models
(phase 4).

## How a photo is taken

```text
horus (Rust, no vendor libraries)
  └─ pantheon-camera-env gst-launch-1.0 -e droidcamsrc ... ! videoflip ! jpegenc ! multifilesink
       └─ droidmedia ─ binder ─ minimediaservice (32-bit, in the Halium container) ─ camera HAL
```

1. Horus starts the GStreamer pipeline as a separate process through the phone's
   `pantheon-camera-env`, so only that process loads Android libraries.
2. It waits for the first frame (about 2.6 s on the F13, at most 10 s), then `warmup_ms` (default
   1000) for exposure to settle.
3. It sends SIGINT, which makes `gst-launch-1.0 -e` finish the current JPEG, and copies the newest
   frame to the output file.

Frames are turned upright with `videoflip` from each camera's `rotation`: the degrees to turn a
frame clockwise for portrait, as Android's camera service reports it.

## Cameras per phone

Each phone lists its cameras in `/etc/pantheon/horus.toml`, from its device overlay
(`devices/<codename>/rootfs/overlay/etc/pantheon/horus.toml`):

```toml
[[camera]]
id = 0           # the camera service's number (droidcamsrc camera-device)
facing = "back"  # back or front
rotation = 90    # 0, 90, 180 or 270
```

Optional keys: `warmup_ms`, and `launcher` (the command that runs a pipeline; default
`["pantheon-camera-env", "gst-launch-1.0"]`).

## Use

```sh
horus list
horus photo --camera 1 --out selfie.jpg
```

The owner runs it without root (`docs/phase-3.md`, Camera). Build for the phone:

```sh
rustup target add armv7-unknown-linux-musleabihf
CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld \
  cargo build --release -p horus --target armv7-unknown-linux-musleabihf
```

The image does not include it yet; packaging the crates is Osiris work.

## Limits

- Photos come from the preview stream (2400x1080 on the F13). Full-resolution stills need
  `droidcamsrc`'s image pad and its `start-capture` signal, which a `gst-launch-1.0` pipeline
  cannot send.
- A photo takes about 4 s, most of it opening the camera.
- The F13's camera service also lists cameras 2 and 3; they are not in its table until tested.
