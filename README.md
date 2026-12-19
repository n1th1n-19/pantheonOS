# PantheonOS

PantheonOS is a small Linux system for old Android phones. It turns a phone you stopped using into a
local AI machine: a voice assistant you name yourself, a chat screen that answers with cards and
controls, a camera that can read and describe what it sees, and an OpenAI-compatible API server for
the other devices in your home. The models run on the phone.

PantheonOS is not related to the Pantheon desktop of elementary OS or to Pantheon the web host.

> **Status: Phase 0.** The repository has the backup tool (Isis), the documentation and the build
> pipeline. Nothing boots on a phone yet. The first target is the Samsung Galaxy F13 (SM-E135F,
> Exynos 850). See the [roadmap](docs/roadmap.md).

## Contents

- [Why](#why)
- [How it works](#how-it-works)
- [What it will do](#what-it-will-do)
- [Phones](#phones)
- [Back up your phone today](#back-up-your-phone-today)
- [Component names](#component-names)
- [Repository layout](#repository-layout)
- [Development](#development)
- [Documentation](#documentation)
- [Safety](#safety)
- [Contributing](#contributing)
- [Related projects](#related-projects)
- [License](#license)

## Why

Old phones still have eight CPU cores, a few gigabytes of memory, a microphone, a speaker, a camera,
Wi-Fi and Bluetooth. What they lack is room: Android and its services take a large share of memory
before any model loads. On the Galaxy F13, Android plus a local AI stack in a chroot left about
1.9 GB for models. PantheonOS removes the Android framework and aims to leave about 3 GB.

Mainline Linux is not an option for most of these phones: it has no drivers for their audio,
camera or Wi-Fi chips. PantheonOS keeps the phone's own Android drivers instead.

## How it works

PantheonOS is Debian with a small Android layer that only drives the hardware, the method Droidian
and Ubuntu Touch use:

```text
Samsung bootloader (never modified)
└─ boot.img: the phone's kernel, rebuilt with Halium options (Atlas)
   └─ Debian 13
      ├─ Halium container: Android's hardware services on the stock vendor partition (Hephaestus)
      ├─ bridges that load the vendor drivers: display, audio, Bluetooth, camera
      ├─ the AI stack: llama.cpp (Athena), speech (Thoth), models (Mimir), API (Hermes)
      ├─ the interface, a single full-screen app (Ra)
      └─ a kill switch on the volume keys that works even if everything else fails (Nemesis)
```

- [libhybris](https://github.com/libhybris/libhybris) lets Linux programs load the phone's Android
  driver libraries.
- Only the processes that talk to drivers load them. The models run as ordinary Linux programs.
- Shared code never checks which phone it is on. Each phone's differences live in
  `devices/<codename>/`.
- Vendor firmware is never redistributed. PantheonOS uses the copy already on your phone.

More in [docs/architecture.md](docs/architecture.md).

## What it will do

Planned for phases 4 to 6. Each line names the component that owns it.

**The assistant**

- Answers to a name you choose during setup, with a wake phrase like "Hey Nova" (Thoth, Gaia).
- Controls the whole phone: Wi-Fi, Bluetooth, volume, services, models, updates (Zeus). Only the
  assistant running on the phone can do this; nothing on the network can.
- Asks before anything risky: reboot, delete, Wi-Fi off, updates, restore.
- Reads your mail, calendar and messages if you connect them, read-only by default.

**The screen**

- Answers with interface, not only text: "What's on today?" returns a timeline card, "set a timer"
  a running timer (Ra, using the open [A2UI](https://a2ui.org) format).
- A custom boot animation and themes shared by boot and interface (Eos).

**For your other devices**

- An OpenAI-compatible API (`/v1/chat/completions`, `/v1/audio/transcriptions`,
  `/v1/audio/speech`, `/v1/embeddings`) on your home network, with tokens (Hermes).
- A system API that opens more of the phone than Android does: charge limits, CPU governors,
  firewall, raw audio and camera, services (Apis).
- [hermod](https://github.com/n1th1n-19/hermod), a PC tool with adb's commands.

**Running well on old hardware**

- Benchmarks each phone and picks threads, quantisation and build (Metis).
- Compressed swap, memory-mapped models and idle model unloading (Kronos).
- A charge limit so a phone that stays plugged in does not swell its battery (Thor).

**Choice of brains**

- Local models by default. Cloud models (Anthropic, OpenAI, Google, OpenRouter, any
  OpenAI-compatible server) are opt-in and never get phone control.

The full list is in [docs/features.md](docs/features.md).

## Phones

| Phone | Model | Chip | State |
|---|---|---|---|
| Samsung Galaxy F13 | SM-E135F | Exynos 850 | Phase 2: PantheonOS boots, SSH over USB, Android container running; no display yet |

Want another phone? Read [docs/porting.md](docs/porting.md) and open a device request issue. A phone
needs an unlockable bootloader, Android 9 or newer, and published kernel source.

## Back up your phone today

Isis copies every partition of a rooted Android phone to your computer and checks each copy against
the phone. Run it before anything else is ever flashed.

You need `adb`, a rooted phone with USB debugging on, `sha256sum` and enough disk space
(about 8 GB for the F13).

```sh
git clone https://github.com/n1th1n-19/pantheonOS
cd pantheonOS

isis/backup.sh --dry-run          # list partitions and sizes; reads only
isis/backup.sh                    # back up to ~/pantheon-backups/<serial>-<date>/
isis/verify.sh ~/pantheon-backups/<serial>-<date>
```

To put one partition back (Samsung, download mode, with
[odin4](https://github.com/Llucs/odin4)):

```sh
isis/restore.sh ~/pantheon-backups/<serial>-<date> boot --dry-run   # show the command
isis/restore.sh ~/pantheon-backups/<serial>-<date> boot             # type "boot" to confirm
```

Isis never writes bootloader partitions and restores identity partitions (IMEI, keys) only with
`--allow-identity`. Full guide: [docs/phase-0-backup.md](docs/phase-0-backup.md).

## Component names

Every part is named after a god. A few you will meet first:

| Name | Part |
|---|---|
| Isis | backup and restore |
| Atlas | the kernel |
| Hephaestus | the Halium container that runs the hardware services |
| Zeus | the assistant's control over the phone |
| Nemesis | the physical kill switch |
| Gaia | first-run setup |
| Ra | the interface |
| Hermes | the API for other devices |
| Osiris | installer and updates |

All of them: [docs/names.md](docs/names.md).

## Repository layout

```text
isis/               backup, verify and restore tools (Phase 0)
devices/            one folder per phone; _template/ to start a new one
docs/               architecture, roadmap, guides, design and per-phone notes
tests/              bats tests with a fake adb and odin4
scripts/            CI checks and the toolchain doctor
.claude/skills/     Claude Code skills: pantheon-backup, pantheon-port
.github/            CI, release workflow, issue and PR templates
```

## Development

```sh
make doctor   # which tools are installed, and how to get the missing ones
make test     # bats tests
make lint     # shellcheck, shfmt, actionlint, markdownlint, typos, file guard
```

- Work on a branch (`feat/*`, `fix/*`, `docs/*`, `ci/*`) and open a pull request; the `ci` check must
  pass.
- Write the failing test first.
- Sign off commits with `git commit -s`. AI attribution lines are rejected by CI.
- Releases go through three channels: `dev` (every merge), `test` (tags like `v0.1.0-rc1`) and
  `stable` (tags like `v0.1.0`, approved by the maintainer).

Details: [docs/workflow.md](docs/workflow.md) and [docs/dev-setup.md](docs/dev-setup.md).

### With Claude Code

The repository is set up for people who build with Claude Code on a laptop. [CLAUDE.md](CLAUDE.md)
holds the rules (above all, ask before writing to a phone), and two skills do the first steps for any
phone:

- `pantheon-backup`: back up and verify a phone with Isis.
- `pantheon-port`: collect a new phone's facts read-only and create its device folder.

Recommended extra skills are listed in [docs/agents.md](docs/agents.md).

## Documentation

| Topic | Document |
|---|---|
| How the system fits together | [architecture](docs/architecture.md), [tech stack](docs/tech-stack.md), [memory budget](docs/ram-budget.md) |
| Plan and progress | [roadmap](docs/roadmap.md), [features](docs/features.md), [changelog](CHANGELOG.md) |
| Using it | [phase 0 backup](docs/phase-0-backup.md), [kernel builds](docs/atlas.md), [Halium image](docs/halium.md), [flashing](docs/flashing.md), [install](docs/install.md), [questions](docs/faq.md) |
| The assistant | [Zeus](docs/zeus.md), [models](docs/models.md), [setup flow](docs/onboarding.md), [generative UI](docs/generative-ui.md) |
| For developers | [system API](docs/apis.md), [hermod protocol](docs/hermod-protocol.md), [porting](docs/porting.md), [dev setup](docs/dev-setup.md), [workflow](docs/workflow.md) |
| Security and licenses | [threat model](docs/threat-model.md), [security policy](SECURITY.md), [licensing](docs/licensing.md) |
| Phones | [Galaxy F13](docs/devices/f13.md) |
| Design | [design brief](docs/design/brief.md) |

## Safety

- Flashing can leave a phone unable to boot. Back up first, and follow only the steps for your exact
  model.
- Unlocking a bootloader erases the phone, and on Samsung it permanently trips Knox.
- Your backup holds your IMEI and device keys. Keep it on your own disks; never upload or commit it.
- Every PantheonOS tool that writes to a phone shows the exact command and asks first.

Report security problems privately: see [SECURITY.md](SECURITY.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md). Good first
contributions: device facts for your phone (with `pantheon-port`), Isis runs on phones other than
the F13, and corrections to the docs.

## Related projects

PantheonOS builds on Droidian, Halium, libhybris, Ubuntu Touch ports for Samsung Exynos phones,
llama.cpp, sherpa-onnx, Slint and A2UI. The full list with what we take from each:
[docs/references.md](docs/references.md).

## License

GPL-3.0, see [LICENSE](LICENSE). Kernel sources keep their GPL-2.0 license and are published for
every supported phone. Vendor firmware is never distributed. Details:
[docs/licensing.md](docs/licensing.md).
