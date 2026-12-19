# Tech stack

## Languages

| Language | Used for |
|---|---|
| Rust | every PantheonOS service and tool |
| Slint | every screen (Ra, Eos, Gaia) |
| Bash with bats tests | flashing and backup scripts |
| C | only inside the kernel and thin libhybris shims |
| Python | only in the training notebooks |

## Components

| Layer | Choice | Notes |
|---|---|---|
| Kernel (Atlas) | the phone's Samsung 4.19 kernel, starting from `physwizz/E135-U-s5` plus fixes from the A13 tree | Droidian config fragments for 4.19; `mer_verify_kernel_config`; `mkbootimg` header v2; `avbtool` |
| Kernel security | 4.19-cip patches (Civil Infrastructure Platform), since mainline 4.19 support ended in December 2024 | small network exposure by design |
| Flashing | `odin4` (Llucs, Apache-2.0); `heimdall` fallback | wrapped by Isis, Osiris and hermod |
| Android layer (Hephaestus) | Halium 13 or 14, armhf, built from source on a PC | LXC container; minimal service set; patched `vndservicemanager` |
| Hardware bridges | libhybris, Droidian's hwcomposer backend for wlroots with `cage`, PulseAudio with `pulseaudio-modules-droid-modern`, bluebinder, droidmedia and gst-droid | armhf on phones with 32-bit vendor libraries |
| Base system | Debian 13 (trixie), arm64 with armhf multiarch; systemd, NetworkManager, BlueZ, nftables, cryptsetup (LUKS2), LVM, btrfs root for snapshots | no desktop shell |
| Image build | debos (from Droidian's `rootfs-templates`) in podman; GitHub's arm64 runners | pinned package versions |
| Packaging | `.deb` everywhere (`cargo-deb` for Rust); `loki-<vendor>-<codename>` per phone | signed apt repository; suites `dev`, `test`, `stable` |
| Version pins | `versions.lock` (name, version, URL, SHA-256) | covers llama.cpp, sherpa-onnx, models, tools |
| Services | Rust 2024 with tokio, axum, zbus, jsonrpsee, serde, rusqlite, tracing to journald, clap | one workspace, one crate per component |
| System API (Apis) | OpenRPC spec, generated SDKs and docs | spec first |
| Interface | Slint: Ra as a Wayland client with the software renderer; Eos on the `linuxfb` backend in the initramfs | GPU rendering only if profiling needs it |
| Generative UI | A2UI v0.9 with our `a2ui-slint` crate | catalog schema doubles as a llama.cpp grammar |
| Language models (Athena) | llama.cpp `llama-server` in router mode, one build per CPU class picked by Metis: `armv8.2-a+fp16` (F13, no dot product), `armv8.2-a+dotprod+fp16` with KleidiAI, plain `armv8-a` | Q4_0 weights, `q8_0` KV cache, memory-mapped files |
| Speech (Thoth) | sherpa-onnx: keyword spotting, voice activity, SenseVoice or Moonshine, Piper or Kitten, speaker embeddings | one runtime |
| Vision and text in images (Horus) | llama.cpp multimodal (SmolVLM2), PaddleOCR through onnxruntime | frames through GStreamer |
| Notes memory (Mnemosyne) | SQLite with sqlite-vec | encrypted with the user's data |
| Offline encyclopedia (Seshat) | libzim, kiwix-tools | ZIM files |
| Tunnels (Indra, Charon) | WireGuard: backported kernel module, or `wireguard-go` | peer allow-lists |
| Security (Anubis) | LUKS2 with PIN unlock, a vault encrypted with age and an Argon2id key from the PIN, bubblewrap and seccomp for plugins, nftables | |
| Connectors | IMAP, CalDAV, Google OAuth device flow, matrix-sdk, TDLib, signal-cli | read-only scopes |
| PC tool (hermod) | Rust with russh, russh-sftp, mdns-sd, clap | Linux, macOS, Windows |
| Docs | Markdown, mdBook on GitHub Pages, Mermaid diagrams | `docs/` is the source |
| Tests | cargo test and nextest, bats, a QEMU arm64 boot test of the root filesystem, Asclepius on real phones | a self-hosted runner with a phone later |
| CI | GitHub Actions pinned by commit, Dependabot, gitleaks, typos, markdownlint, lychee, cargo-deny | environments `dev`, `test`, `stable` |
| Training | Colab notebooks: openWakeWord trainer, Unsloth LoRA for FunctionGemma | outputs pinned in `versions.lock` |
