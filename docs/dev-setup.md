# Development setup

## Phase 0 tools

| Tool | Install | Used for |
|---|---|---|
| bats | `npm i -g bats` | tests |
| shellcheck | `pip install --user shellcheck-py` | shell lint |
| shfmt | `pip install --user shfmt-py` | shell formatting |
| actionlint | `pip install --user actionlint-py` | workflow lint |
| markdownlint-cli2 | `npm i -g markdownlint-cli2` | docs lint |
| typos | `pip install --user typos` | spelling |
| lychee (optional) | `cargo install lychee` | link check; CI runs it anyway |
| adb | Android platform-tools | Isis on stock Android |
| odin4 | [Llucs/odin4](https://github.com/Llucs/odin4) | flashing Samsung phones |

Check what is missing with `make doctor`, then run `make test` and `make lint`.

## Later phases

These get exact versions in each phase's plan:

- Rust stable with `cargo-zigbuild` and the targets `aarch64-unknown-linux-gnu` and
  `armv7-unknown-linux-gnueabihf`.
- podman and debos for the root filesystem.
- `repo` and about 200 GB of disk for the Halium build (phase 1b).
- The Samsung clang toolchain listed in each phone's kernel notes.

## Commit setup

```sh
git config user.name "Your Name"
git config user.email "you@example.com"
git commit -s   # every commit is signed off
```
