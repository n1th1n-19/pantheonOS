# Contributing

Thanks for helping. PantheonOS touches real phones, so the rules below put safety first.

## Before you start

- Read [docs/architecture.md](docs/architecture.md) and the current phase in
  [docs/roadmap.md](docs/roadmap.md).
- For a new phone, start with [docs/porting.md](docs/porting.md) and open a device request issue.
- Set up the tools: [docs/dev-setup.md](docs/dev-setup.md), then `make doctor`.

## Making a change

1. Branch from `main`: `feat/...`, `fix/...`, `docs/...` or `ci/...`.
2. Write the failing test first, watch it fail, then make it pass. Shell scripts use bats in
   `tests/`.
3. Run `make test` and `make lint`.
4. Commit with a Conventional Commit subject and a sign-off: `git commit -s -m "fix(isis): ..."`.
5. Open a pull request and fill in the template. The `ci` check must pass before merge.

## Rules

- Anything that writes to a phone asks the user first and shows the exact command.
- Never write bootloader partitions. Never commit backups, firmware, PIT files or vendor libraries.
- Phone-specific values belong in `devices/<codename>/`, not in shared code.
- New components get a god's name, added to [docs/names.md](docs/names.md) in the same pull request.
- No AI attribution lines in commits or pull requests. Using AI tools is fine; the sign-off means you
  reviewed the change and can submit it under the project's license.
- Docs are plain and specific: no invented numbers, no marketing words.

## Sign-off

By signing off you agree to the [Developer Certificate of Origin](https://developercertificate.org):
you wrote the change or have the right to submit it under GPL-3.0. CI checks every commit.

## Conduct

Everyone follows the [Code of Conduct](CODE_OF_CONDUCT.md).
