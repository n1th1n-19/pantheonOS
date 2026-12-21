# Phase 4: the AI stack on the F13

Phase 3 left a phone where every part passes Asclepius and about 3.1 GB of memory is free at idle.
Phase 4 runs language models on it and serves them to the phone and to paired PCs.

Pass criteria from the [roadmap](roadmap.md): the API answers from a PC, a request without a token
gets 401, and a model too big for free memory is refused.

## What is already known

- The Exynos 850's Cortex-A55 cores (r0p1) have no dot-product instructions, so llama.cpp's dotprod
  and KleidiAI kernels do not apply. One build for `armv8.2-a+fp16` is enough; Metis does not need to
  pick between builds on this phone.
- Speeds measured under stock Android ([models.md](models.md)): 1 to 1.2B models at about 11 tokens
  per second, 2B at 5, 3B at 4, all on 8 threads.
- Mimir already has the catalog with pinned hashes and the fit check (`mimir check`).
- The root filesystem is armhf; the kernel is arm64 and `dpkg` already accepts arm64 packages.
  Nothing arm64 is installed yet, not even the C library.

## Status (2026-12-22)

| Step | State | Notes |
|---|---|---|
| 1. Athena build | works | `athena/build.sh` makes `pantheon-athena_13569_arm64.deb` in about 8 minutes; installed with `dpkg -i` on the phone |
| 2. Athena service | works | `pantheon-athena.service` starts at boot; the first request loads the model (8.5 s to the first answer), five idle minutes unload it |
| 3. Mimir downloads | works | `mimir pull` fetched LFM2.5 1.2B on the phone (663 MiB, about 5 minutes), resumed after an interrupted first try, and Athena served it after the restart |
| 4. Hermes | works | all three pass criteria, from the laptop over Wi-Fi; see [hermes.md](hermes.md) |
| 5a. Metis | works | `metis tune` measured 4 to 8 threads and set 7; chat generation went from 9.5 to 12.1 tokens/s with Thoth listening ([metis.md](metis.md)) |
| 5b. Thoth | works, not yet tried with a person speaking | `thoth/build.sh` makes `pantheon-thoth_1.13.8_arm64.deb` with the `thoth` daemon; wake phrase, question, answer from Hermes and the spoken answer work on the phone, about 4 s from the end of the question to the end of the spoken answer ([thoth.md](thoth.md)) |
| 5c. Apis core | works | `pantheon-apis.service` serves system, memory, battery, thermal, model and chat methods on `/run/apis/apis.sock` from the spec in `apis/spec/openrpc.json`; under 1 MB of memory ([apis.md](apis.md)) |

Athena on Debian, measured with `llama-bench` (Qwen3.5 0.8B Q4_0, 8 threads, 2 runs): prompt
60.5 tokens/s, generation 12.8 tokens/s, the same as under Android (60 and 11.7). `llama-server`
was ready 6 s after start, answered a chat request at 12.6 tokens/s and used 1.3 GB.

The service runs `llama-server` in router mode as a dynamic user, on 127.0.0.1:8080 only, with
models in `/userdata/pantheon/models` (the root filesystem has 3 GB free, userdata 44 GB). The
router itself uses 10 MB; it starts one child server per loaded model. With Qwen3.5 0.8B loaded
the child used 1.3 GB, and after the idle timeout it fell to 140 MB and used memory went back from
1372 to 739 MiB.

Athena's router reads the models folder only when it starts; llama.cpp reloads its list only after
its own Hugging Face downloads. `mimir pull` therefore restarts `pantheon-athena.service`, which
unloads a model that was loaded.

Hermes checked on the phone after a reboot: the service started with Athena and used under 1 MB.
From the laptop over Wi-Fi (with `LISTEN=0.0.0.0:8081` set for the test, then removed):

- no token and a wrong token got 401;
- `lfm2.5-1.2b` answered "Madrid" at 12.1 tokens/s, and a streamed answer came through in 33
  chunks;
- with 800 MiB held by another process, `granite-4.2-3b` (2643 MiB needed, 2319 MiB available) got
  503 `insufficient_memory`, while `qwen3.5-0.8b` was still served.

The build turns OpenMP off: the cross toolchain's `libgomp` cannot be linked statically, and
ggml's own thread pool gave the speeds above.

## The image

`athena/build.sh` makes `pantheon-athena` (arm64), `thoth/build.sh` makes `pantheon-thoth` (arm64) and
`osiris/tools.sh` makes `pantheon-tools` (armhf: `/usr/bin/horus`, `mimir`, `hermes`, `metis` and
`apis`). `osiris/rootfs.sh --debs` takes one folder, so put every local package in it:

```sh
rustup target add armv7-unknown-linux-musleabihf   # once, for osiris/tools.sh
athena/build.sh && thoth/build.sh && osiris/tools.sh
mkdir -p ~/.cache/pantheon/debs
cp ~/.cache/pantheon/hephaestus/libhybris/*.deb ~/.cache/pantheon/hephaestus/minimedia32/*.deb \
  ~/.cache/pantheon/athena/*.deb ~/.cache/pantheon/thoth/*.deb ~/.cache/pantheon/osiris/tools/*.deb \
  ~/.cache/pantheon/debs/
osiris/rootfs.sh --ssh-key ~/.ssh/pantheon_ed25519.pub --device f13 --debs ~/.cache/pantheon/debs
```

The services for Athena and Hermes are in the image and start only once their packages are
installed. The first build with all four package sets (2026-12-21) found that the recipe installed
local packages before adding arm64, fixed in `local-debs.sh`. The phone ran that image,
swapped in over SSH ([install.md](install.md), Updating an installed phone without flashing): all
eight Asclepius tests pass, Wi-Fi came back on its own, and Hermes answered with the token and gave
401 without it.

The second image (2026-12-22) adds Thoth, Metis and Apis, which had been installed by hand. The
build took 13 minutes. After the swap the phone was back on Wi-Fi 40 s into the boot; Athena, Hermes,
Apis, Thoth and PulseAudio were active with no failed units, Athena kept the 7 threads Metis set,
all eight Asclepius tests passed with Thoth listening, and Hermes answered at 12.0 tokens per second.

## Steps

One step per pull request, each checked on the phone before the next.

1. **Athena build.** `athena/build.sh` cross-builds `llama-server` for arm64 in a `debian:trixie`
   container (`crossbuild-essential-arm64`) at the commit pinned in `athena/llama.lock`, statically
   linked so the armhf system needs no arm64 libraries, and packages it as
   `pantheon-athena_<version>_arm64.deb` (`/usr/lib/pantheon/athena/llama-server`). Check: a catalog
   model answers on the phone, and the speed matches the Android figures.
2. **Athena service.** A systemd unit runs `llama-server` in router mode as its own user, bound to
   127.0.0.1, with models under `/var/lib/pantheon/models` and one model loaded at a time. Check: the
   unit starts at boot and loads a model on the first request.
3. **Mimir downloads.** `mimir pull ID` downloads the pinned file, resumes a broken download,
   verifies the SHA-256, and stores it where Athena reads models. Check: `mimir pull qwen3.5-0.8b` on
   the phone.
4. **Hermes.** A Rust (axum) gateway in front of Athena with an OpenAI-style API
   (`/v1/chat/completions`, `/v1/models`): bearer tokens from a root-owned file, 401 without one,
   and a Mimir fit check before a model loads, refused with an error that says how much memory it
   needs. Listens on the LAN only when enabled. Check: the three pass criteria, from the laptop.
5. **Thoth, Metis and Apis core.** Voice (sherpa-onnx), the benchmark that picks thread counts, and
   the first Apis methods get their own plan once Hermes works.

## Not in this phase

TLS and QR pairing for Hermes (phase 5, with Anubis), tool calling through Zeus, cloud models, the
Ra interface.
