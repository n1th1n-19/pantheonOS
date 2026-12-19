# PantheonOS

PantheonOS is a small Linux system for old Android phones. It turns a phone you stopped using into a
local AI machine: a voice assistant, a chat app, a camera that can describe what it sees, and an
OpenAI-compatible API server for your other devices. The models run on the phone itself.

It is built on Debian and reuses each phone's own Android drivers through
[Halium](https://halium.org) and [libhybris](https://github.com/libhybris/libhybris), the same
method used by Droidian and Ubuntu Touch. No Android framework runs, which leaves more memory for
models.

PantheonOS is not related to the Pantheon desktop of elementary OS or to Pantheon the web host.

## Status

Phase 0: the backup tool, the documentation and the build pipeline. Nothing here boots on a phone
yet. The first target phone is the Samsung Galaxy F13 (SM-E135F, Exynos 850).

See [docs/roadmap.md](docs/roadmap.md) for the phases and what passes each one.

## Back up your phone first

Before anything is flashed, back up every partition with Isis:

```sh
isis/backup.sh --dry-run     # list partitions and total size, reads only
isis/backup.sh               # full backup to ~/pantheon-backups/
isis/verify.sh ~/pantheon-backups/<serial>-<date>
```

Read [docs/phase-0-backup.md](docs/phase-0-backup.md) before running it. The backup contains your
IMEI and device keys: keep it private and never commit it.

## Names

Every part of PantheonOS is named after a god: Atlas is the kernel, Isis does backups, Zeus is the
assistant's control over the phone, Nemesis is the physical kill switch. The full list is in
[docs/names.md](docs/names.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md). Porting a new phone starts with
[docs/porting.md](docs/porting.md). If you use Claude Code, [CLAUDE.md](CLAUDE.md) and the skills in
`.claude/skills/` set it up for this repo.

## License

GPL-3.0. See [LICENSE](LICENSE). Kernel sources keep their GPL-2.0 license. Vendor firmware is never
distributed: PantheonOS uses the copy already on your phone.
