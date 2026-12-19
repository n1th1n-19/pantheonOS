# Workflow

## Branches and pull requests

- `main` is protected: changes arrive through pull requests, the `ci` check must pass, history stays
  linear (squash merges), and force pushes and deletion are blocked.
- Branch names: `feat/*`, `fix/*`, `docs/*`, `ci/*`. One topic per branch.
- Commit subjects follow Conventional Commits, for example `feat(isis): verify hashes on the phone`.
- Every commit is signed off (`git commit -s`) under the
  [Developer Certificate of Origin](https://developercertificate.org).
- No AI attribution lines in commits or PRs (`Co-Authored-By` naming an AI tool, "Generated with").

## CI

The `ci` workflow runs on every pull request and on `main`:

| Job | Checks |
|---|---|
| shell | shellcheck and shfmt on every shell script and bats file |
| workflows | actionlint on every GitHub Actions workflow |
| test | all bats tests |
| markdown | markdownlint |
| links | links inside the repository, offline |
| typos | spelling |
| secrets | gitleaks over the whole history |
| guard | no partition images, firmware archives or files over 5 MiB |
| commits | DCO sign-off and no AI attribution, pull requests only |
| ci | passes only when all of the above passed or were skipped; this is the required check |

A weekly job checks external links. Dependabot updates the pinned Actions.

## Environments and release channels

| Environment | Triggered by | Approval |
|---|---|---|
| `dev` | every push to `main` | automatic; builds an artifact on the workflow run |
| `test` | a tag like `v0.1.0-rc1` | automatic; publishes a prerelease |
| `stable` | a tag like `v0.1.0` | the maintainer approves the deployment |

The same three names become the Osiris update channels once PantheonOS installs on phones.

## Releases

1. Update `CHANGELOG.md` on a branch and merge it.
2. Tag `main`: `git tag -a v0.1.0-rc1 -m "v0.1.0-rc1"` (or `-s` to sign it) and push the tag.
3. The `release` workflow builds `isis-<version>.tar.gz` and `SHA256SUMS` and publishes them through
   the matching environment.
