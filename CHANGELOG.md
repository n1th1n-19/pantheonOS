# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

### Added

- Osiris: `osiris/userdata.sh` builds the phone's userdata image (ext4 without features the 4.19
  kernel cannot mount) holding the system images; `osiris/sparse.py` writes and reads Android sparse
  images with the standard library only.
- Atlas: `pack-boot.sh --ramdisk` replaces the ramdisk too.
- Hephaestus: `hephaestus/fetch.sh` downloads UBports' prebuilt Halium 14 image pinned in
  `hephaestus/halium.lock` and extracts `android-rootfs.img`; it is multilib, so no local Halium
  build is needed for 32-bit vendors.
- Mimir: `crates/mimir` with the pinned model catalog and the `mimir` tool (`list`, `check`, `url`,
  `verify`); a model fits when weights, projector, KV cache and runtime buffers fit in MemAvailable.
- Atlas: `atlas/build.sh` builds a phone's kernel from pinned sources in a container and checks the
  Halium config; `atlas/pack-boot.sh` swaps the kernel inside a stock `boot.img`. Galaxy F13 kernel
  config in `devices/f13/kernel/`.

### Changed

- Phase 2 boots on the Galaxy F13: Debian 13 with the Halium 14 container running, SSH over USB, 3.1 GB of memory available.

- Phase 1 passed on the Galaxy F13: the Atlas kernel boots Android with root, Wi-Fi and audio.

- The Galaxy F13 has no dot-product instructions (Cortex-A55 r0p1); docs and speed estimates now say so.
- Mimir uses each model's runtime memory measured on the F13 (443 to 793 MiB) instead of a fixed
  300 MiB; docs list measured speeds (Qwen3.5 0.8B and LFM2.5 1.2B about 11 tokens/s, Qwen3.5 2B 5.3,
  Granite 4.2 3B 4.0).

## [0.0.1-rc1] - 2026-12-19

### Added

- Isis backup tools: `isis/backup.sh` (with `--dry-run`, `--with-data`, `--device`),
  `isis/verify.sh` and `isis/restore.sh`, with hashes checked on the phone and on the PC, typed
  confirmation before flashing, and guards for bootloader and identity partitions.
- Device files for the Galaxy F13 and a template for new phones.
- CI: shell lint and tests, docs lint, offline link check, spelling, secret scan, a guard against
  images and big files, workflow lint, and DCO and AI-attribution checks on commits.
- Release workflow with `dev`, `test` and `stable` channels.
- Phase 0 documentation: architecture, names, roadmap, backup and flashing guides, threat model,
  porting guide, system API, generative UI, setup flow and models; a detailed README.
