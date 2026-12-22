# PantheonOS

PantheonOS is a small Linux system for old Android phones. It turns a phone you stopped using into a
local AI machine: a voice assistant you name yourself, a chat screen that answers with cards and
controls, a camera that can read and describe what it sees, and an OpenAI-compatible API server for
the other devices in your home. The models run on the phone.

PantheonOS is not related to the Pantheon desktop of elementary OS or to Pantheon the web host.

> **Status: Phase 3, hardware bring-up on the Samsung Galaxy F13** (SM-E135F, Exynos 850).
> PantheonOS boots on the phone with display, touch, Wi-Fi, charging and audio working. There is no
> assistant or interface yet. See [Status](#status) and the [roadmap](docs/roadmap.md).

## Contents

- [Status](#status)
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

## Status

Updated 2026-12-20. 🟢 works, 🟡 partly done or untested, 🔴 broken or not started. Details are in
[docs/phase-3.md](docs/phase-3.md).

### Ports

| Phone | State | Notes |
|---|---|---|
| Samsung Galaxy F13 (SM-E135F) | 🟡 | boots PantheonOS; hardware bring-up in progress |
| Any other phone | 🔴 | none yet; ask with a `device-request` issue |

### Hardware on the F13

| Part | State | Notes |
|---|---|---|
| Kernel | 🟢 | our own build (Atlas) boots, with a patch for touch |
| Display | 🟢 | `phoc` on the hwcomposer backend, 1080x2408 at 60 Hz |
| GPU (Mali-G52) | 🟢 | GLES 3.2 through libhybris for the compositor |
| Touch | 🟢 | Himax HX83112F; the kernel reloads its firmware at every panel power-on |
| Wi-Fi | 🟢 | NetworkManager on `wlan0` |
| USB networking | 🟢 | SSH at `172.16.42.1` |
| Charging | 🟢 | over USB, capped at 80 % |
| Battery readings | 🟢 | level, voltage, current, temperature in sysfs |
| Screen off and on | 🟡 | touch patch covers it; nothing turns the screen off yet |
| Power key | 🟡 | long press powers off, which Samsung turns into a reboot while USB is connected |
| Charging while off | 🔴 | needs Samsung's charger mode in the boot image |
| Audio | 🟢 | speaker through PulseAudio and the vendor audio HAL |
| Microphone | 🟢 | recorded through the same HAL |
| Bluetooth | 🟢 | bluebinder and BlueZ on the vendor HAL; scans find nearby devices; pairing and audio not tested |
| Sensors | 🔴 | `sensorfwd` fails at boot |
| Camera | 🟡 | front and back cameras give frames through GStreamer with a 32-bit camera service; no camera app yet |

### Components

| Component | Job | State | Notes |
|---|---|---|---|
| Isis | backup and restore | 🟢 | tested on the F13 |
| Atlas | kernel builds | 🟢 | pinned sources, config check, per-phone patches, boot image packing |
| Hephaestus | Android hardware layer | 🟢 | Halium 14 container on the stock vendor partition; libhybris rebuilt with an ABI fix ([droidian/libhybris#4](https://github.com/droidian/libhybris/issues/4)) |
| Osiris | image builder, installer, updates | 🟡 | builds `rootfs.img` with every fix; not flashed yet; no installer or updates |
| Iris | Wi-Fi | 🟢 | NetworkManager |
| Thor | power and battery | 🟡 | charge cap and touch boost ([docs/thor.md](docs/thor.md)) |
| Mimir | models | 🟡 | early Rust code |
| Ra | interface | 🟡 | Slint under `phoc`, started at boot; draws A2UI surfaces with touch; no home screen yet ([docs/ra.md](docs/ra.md)) |
| Eos | boot animation | 🟡 | the bootloader shows the PantheonOS logo from power on, then the animated splash under `phoc` from about 35 s ([docs/eos.md](docs/eos.md)) |
| Apollo | audio | 🟢 | PulseAudio on the vendor HAL; no volume keys or routing yet |
| Janus | Bluetooth | 🟡 | BlueZ controller up at boot with the phone's own address; no pairing UI yet |
| Horus | camera and vision | 🟡 | `horus photo` takes upright photos from the front and back cameras; vision not started ([docs/horus.md](docs/horus.md)) |
| Asclepius | hardware self-test | 🟢 | `asclepius` tests audio, Bluetooth, camera, charging, display, memory, touch and Wi-Fi; all pass on the F13 ([docs/asclepius.md](docs/asclepius.md)) |
| Athena | AI engine | 🟡 | llama.cpp's `llama-server`, built for the phone by `athena/build.sh`; `pantheon-athena.service` serves models on 127.0.0.1 and loads them on demand; a 0.8B model answers at about 12.5 tokens/s ([docs/phase-4.md](docs/phase-4.md)) |
| Hermes | API gateway | 🟡 | OpenAI-style API in front of Athena with tokens and a memory check; LAN only when opened, no TLS yet ([docs/hermes.md](docs/hermes.md)) |
| Thoth | voice | 🟡 | `pantheon-thoth.service` answers "Hey Pantheon" questions out loud through Hermes, all on the phone; tested with the phone's own speaker, not yet with a person ([docs/thoth.md](docs/thoth.md)) |
| Metis | per-phone tuning | 🟡 | `metis tune` measures llama.cpp thread counts under the phone's real load and sets Athena's; 7 of 8 on the F13 ([docs/metis.md](docs/metis.md)) |
| Apis | system API | 🟡 | `apis` daemon on a Unix socket: system, memory, battery, thermal, models and chat methods from an OpenRPC spec; no D-Bus, events or permission grants yet ([docs/apis.md](docs/apis.md)) |
| Zeus | phone control | 🔴 | not started |
| Gaia, Anubis, Nemesis | setup, security, kill switch | 🔴 | not started |

### Known problems

- `sensorfwd` fails once at boot and comes up on its restart; a helper run by `lxc-android-notify`
  aborts and the script carries on.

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
| Samsung Galaxy F13 | SM-E135F | Exynos 850 | Phase 3: boots; display, touch, Wi-Fi, charging, audio, Bluetooth and camera work |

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
