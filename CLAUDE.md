# PantheonOS: rules for AI agents

PantheonOS is a Debian + Halium Linux system that turns old phones into local AI machines. Read
`docs/architecture.md` first, then `docs/roadmap.md` for the current phase.

## Safety (phones can be bricked)

- Ask the user before any command that writes to a phone: `odin4`, `heimdall flash`, `dd of=`,
  `fastboot flash`, `hermod sideload`, `isis/restore.sh`. Show the exact command first.
- Never write bootloader partitions (`sboot`, `bota*`, `bl*`, `keystorage`, `uh`, `up_param`
  except in the Eos logo gate with a verified backup). Hard-brick recovery on Exynos phones is not
  available.
- Never write `efs`, `sec_efs`, `cpefs` or `persist` unless the user restores their own backup and
  passes `--allow-identity`.
- One change per boot, so a broken boot points at one change.
- Reading from a phone (`adb shell getprop`, `cat /proc/...`, `isis/backup.sh --dry-run`) is fine.

## Repository rules

- Backups, firmware, PIT files and vendor blobs never enter git. `.gitignore` and the CI `guard`
  job enforce it; do not work around them.
- Shared code never checks which phone it runs on. Differences live in `devices/<codename>/`.
- Every component is named after a god (`docs/names.md`). New components get a god name too; add it
  to the table in the same PR.
- Test first: write the failing test, watch it fail, then write the code. Shell scripts are tested
  with bats (`tests/`), Rust with `cargo test`.
- Writing follows antislop (no em dashes, no buzzwords, no invented numbers). If antislop is not
  installed: `npx antislop-ai`.

## Git

- Work on a branch: `feat/*`, `fix/*`, `docs/*`, `ci/*`. Open a PR into `main`; CI must pass.
- Conventional Commit subjects (`feat(isis): verify hashes on the phone`).
- Sign off every commit (`git commit -s`, DCO).
- `.claude/hooks/block-dangerous-git.sh` blocks force pushes, pushes to `main`, `reset --hard`,
  `clean -f`, `branch -D` and `checkout .`/`restore .`. Ask the user to run those themselves.
- No AI attribution in commits or PRs: no `Co-Authored-By` for an AI, no "Generated with" lines. CI
  rejects them.

## Commands

```sh
make doctor   # check the toolchain
make test     # bats tests
make lint     # shellcheck, shfmt, markdownlint, typos
```
