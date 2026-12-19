# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

### Added

- Mimir: `crates/mimir` with the pinned model catalog and the `mimir` tool (`list`, `check`, `url`,
  `verify`); a model fits when weights, projector, KV cache and runtime buffers fit in MemAvailable.
- Atlas: `atlas/build.sh` builds a phone's kernel from pinned sources in a container and checks the
  Halium config; `atlas/pack-boot.sh` swaps the kernel inside a stock `boot.img`. Galaxy F13 kernel
  config in `devices/f13/kernel/`.

### Changed

- The Galaxy F13 has no dot-product instructions (Cortex-A55 r0p1); docs and speed estimates now say so.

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
