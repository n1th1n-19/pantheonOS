# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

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
