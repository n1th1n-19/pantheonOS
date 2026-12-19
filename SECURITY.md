# Security

## Reporting a problem

Report security problems privately through
[GitHub's advisory form](https://github.com/n1th1n-19/pantheonOS/security/advisories/new), not in a
public issue. Include the phone, the build and the steps to reproduce.

You will get a reply within 7 days. Fixes are released on the `stable` channel and credited to you
unless you ask otherwise.

## What counts

- Anything that lets another device control the phone or read the owner's data.
- Anything that makes a PantheonOS tool write to a partition without asking first.
- Leaks of backups, keys, tokens or identity data.
- Ways to get around Zeus, Anubis permissions or the Nemesis kill switch.

The design and its assumptions are in [docs/threat-model.md](docs/threat-model.md).

## Supported versions

Only the latest release on the `stable` channel gets security fixes. Before the first stable
release, only `main` is supported.
