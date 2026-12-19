# Roadmap

Each phase gets its own detailed plan before work starts. A phase is done when its pass criteria
are met on a real phone, not when the code is written.

| Phase | Goal | Pass criteria | Writes to the phone |
|---|---|---|---|
| 0 | Repository, CI, docs, Isis backup tool | CI green on `main`; Isis tests pass; docs published | none |
| 0b | Run the real backup; record facts read-only (stock `boot.img` header, PIT, `/proc/cmdline`, battery controls) | `isis/verify.sh` passes on the backup; [devices/f13.md](devices/f13.md) updated | none |
| 1 | Atlas kernel under stock Android | Android still boots and `uname -r` shows `-atlas`; Halium config check clean; restore of the stock `boot.img` rehearsed with `odin4` | `boot`, `vbmeta` (asks first) |
| 1b | Halium 14 system image: UBports' prebuilt multilib arm64 image, pinned and hash-checked; see [halium.md](halium.md) | `hephaestus/fetch.sh` verifies and extracts it (done) | none |
| 2 | Debian with the Halium container; plan in [phase-2.md](phase-2.md) | SSH over USB with hermod; container running; `test_hwcomposer` draws; Eos shows | `userdata` (asks first; Android kept until phase 3 passes) |
| 3 | Hardware: display, touch, charging, Wi-Fi, audio, microphone, Bluetooth, camera last; status in [phase-3.md](phase-3.md) | one test script per part passes on the phone; idle memory measured | none |
| 4 | AI stack: Athena, Thoth, Mimir, Metis, Hermes, Apis core | API answers from a PC; requests without a token get 401; a model too big for free memory is refused | none |
| 5 | Ra interface, generative UI, Gaia setup, Anubis encryption, plugins, connectors | a fresh phone goes through Gaia and answers `Hey <name>, what's on today?`; 24 hour soak with no out-of-memory kill | none |
| 6 | Osiris installer and updates, Indra, Persephone, porting guide, a second phone | release on the `stable` channel; a second phone boots | per install |

## Risks known today

- The F13's vendor libraries are 32-bit only, so every process that loads them must be armhf, and
  the Halium 14 image must carry 32-bit libraries. UBports' prebuilt arm64 image does (multilib).
- Its bootloader is binary E and stock firmware for this exact build is not published, so the
  phase 0 backup is the only way back to stock. Hard-brick recovery is not available.
- No Linux port of this kind exists yet for any Exynos 850 phone. The closest references are
  Ubuntu Touch on the Galaxy A50 (Exynos 9610) and the A13 mainline work.
- Camera support on Samsung Halium ports is unproven. PantheonOS ships without it if it stalls.

The full reasoning is in [architecture.md](architecture.md) and [references.md](references.md).
