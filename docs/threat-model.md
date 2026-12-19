# Threat model

First version, written in phase 0. Each phase updates the parts it builds.

## What we protect

1. The phone itself: a brick from a bad write is the worst outcome.
2. The owner's identity data: IMEI, serial, device keys (`efs`, `sec_efs`, key stores).
3. The owner's content: mail, calendar, messages, notes, chat history, voice samples.
4. Control of the phone: who can make it act (Zeus).
5. Credentials: cloud API keys, OAuth tokens, Hermes tokens.

## Who we defend against

- Someone on the same Wi-Fi network.
- A malicious web page, email, message or document read by the assistant (prompt injection).
- A malicious or buggy plugin.
- A malicious model file.
- A cloud model provider seeing more than the owner chose to send.
- Someone with physical access to a locked phone.

Out of scope: an attacker with root on the owner's PC, and hardware attacks on the chip.

## Threats and the defence for each

| Threat | Defence | Component |
|---|---|---|
| Bad flash bricks the phone | Bootloader partitions are never written; every write asks first; Isis backups with hashes; restore rehearsed in phase 1 | Isis, Osiris, CLAUDE.md |
| Backup leaks IMEI and keys | Backups live outside the repo with mode 700; `.gitignore` and the CI guard block images | Isis, CI |
| Network peer calls the API | Hermes is off until set up; bearer tokens; TLS pinned at pairing; LAN only; rate limits; no control tools | Hermes, Anubis |
| Network peer takes over the phone | Zeus has no network port; control scopes are local only; SSH listens on USB until the owner enables Wi-Fi SSH, keys only | Zeus, Apis, hermod |
| Injected text makes the assistant act | Content from mail, web, files and messages can never trigger Zeus, jobs or plugin installs; risky actions ask first | Zeus, Thoth |
| Cloud model acts on the phone | Cloud models get no tools | Zeus, Gaia |
| Generated screen imitates a PIN or permission prompt | Security screens are hand-built on a reserved layer generated surfaces cannot cover | Ra |
| Plugin oversteps | bubblewrap and seccomp sandbox; only the Apis permissions it declared; privileged scopes need the PIN | Prometheus, Anubis |
| Malicious model file exploits the loader | Catalog models are pinned by hash; files added by hand are flagged before loading | Mimir |
| llama.cpp RPC exposed | Indra uses it only inside WireGuard between paired phones, with peer allow-lists, and keeps llama.cpp current | Indra |
| Stolen locked phone | LUKS2 encryption unlocked by PIN; the credential vault is keyed from the PIN | Anubis |
| Old kernel with known bugs | Track 4.19-cip patches; keep listening services to a minimum | Atlas |
| The assistant itself misbehaves | Nemesis kill switch on the volume keys, outside every other service; safe boot with Volume Down | Nemesis |
| Secrets pushed to the public repo | gitleaks over the whole history on every pull request | CI |

## Open questions

- Whether vendor services inside the Halium container need network access, and how to firewall
  them (phase 2).
- How the pairing QR code proves the phone's identity on first contact (phase 4).
