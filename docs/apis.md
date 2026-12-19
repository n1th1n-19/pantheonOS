# Apis: the system API

One documented, versioned API covers every part of the phone. Apps, plugins, scripts, hermod and Zeus
all use the same calls. Android hides many of these; PantheonOS opens them, behind permissions.

## Transports

- On the phone: D-Bus (`org.pantheon.*`) and JSON-RPC 2.0 on the Unix socket `/run/apis.sock`. The
  caller is identified with `SO_PEERCRED`.
- From paired devices: HTTP and WebSocket through Hermes, with scoped tokens.
- Command line: `apis <service>.<method> --json` on the phone, `hermod apis ...` from a PC.
- Events: every change is published on a bus, for example `apis.subscribe("battery.*")`.

The spec comes first: one OpenRPC and JSON Schema description in `apis/spec/` generates the
reference docs and SDKs for Rust, Python, TypeScript and Go. CI fails when the code and the spec
disagree.

## Services

| Area | Calls | Not available on stock Android |
|---|---|---|
| AI | chat, embeddings, rerank, vision, speech to text, text to speech, wake phrase registration, speaker check | system-wide local models for any app |
| Assistant | register tools the assistant can call, intents, memory, long-running tasks | an open tool registry |
| Models | list, pull, load, unload, pin, memory fit, benchmark | yes |
| Audio | raw PCM in and out, routing, per-stream volume, voice activity events | |
| Camera | raw frames, stills, streams into a model | |
| Sensors | raw streams at a chosen rate | |
| Power | battery, charge limit, charging on and off, wake locks, CPU governor and frequency, thermal zones, reboot and power off | charge control and governors |
| Memory | zram size and stats, per-process memory, pressure events, kill policy | |
| Processes and services | list, start, stop, restart, resource limits, logs | root-level service control |
| Network | Wi-Fi, Bluetooth including GATT, firewall rules, WireGuard tunnels, per-app network switch, mDNS | a firewall API |
| Display and input | brightness, power, rotation, screenshots, recording, input injection, overlays | input injection |
| UI | render generated screens (A2UI), pin them as widgets, read theme tokens | native generated UI for any app |
| Notifications and haptics | post, update, actions, spoken announcements, vibration patterns | |
| Storage | files under `/home`, volumes, encryption state, snapshots | |
| Packages and updates | install and remove plugin packages, channels, rollback | |
| Connectors | read mail, calendar and messages | |
| Scheduler | timed jobs and triggers such as "when charging and on Wi-Fi" | |
| Cluster | join, leave, share compute | |
| Security | grants, tokens, audit log, kill switch state (read only) | |
| System | kernel log, allow-listed kernel settings, device info, hardware tests | |

## Permissions

- **Normal**: granted automatically and logged.
- **Sensitive**: the user approves on screen the first time. Microphone, camera, mail, location,
  memory, UI rendering.
- **Privileged**: needs the PIN plus a signed plugin or the developer switch. Input injection,
  firewall, power, package install, service control.
- **Off limits for everyone**: bootloader partitions, `efs`, disabling Nemesis.

Grants are per app or plugin, can be revoked, and appear in Saga. Callers over the network (Hermes
tokens) get AI, read and notification scopes only. Control scopes stay on the phone.

## Phasing

- Phase 0: this document.
- Phase 4: the spec plus the AI, models, memory and power services.
- Phase 5: the remaining services, SDK generation and the docs site.
