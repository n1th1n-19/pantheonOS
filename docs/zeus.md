# Zeus: the assistant's control over the phone

The assistant running on the phone can control the whole phone. Nothing remote can.

## Who can call Zeus

- Thoth (voice) and Ra (the on-screen chat), over the root-owned socket `/run/zeus.sock`. Zeus
  checks the caller's process with `SO_PEERCRED`. There is no network port.

## Who never can

- Devices using the Hermes API, other phones, PCs.
- Cloud models chosen in Gaia. They get no tools. If a cloud answer suggests a phone action, Ra
  shows it as a suggestion the user has to say or tap.
- Text that came from outside: web pages, files, emails, messages, calendar events, API prompts.

## What Zeus can do

Each capability is a named tool with a schema. There is no raw shell.

- Wi-Fi and Bluetooth: on, off, connect, pair.
- Volume, brightness, screen on and off.
- CPU governor, charge limit.
- Start, stop and restart services (through Odin).
- Install, delete, load and unload models (through Mimir).
- Files under `/home`.
- Firewall rules (through Anubis).
- Reboot, power off, updates (through Osiris), backups (through Isis).

## Ask first

These need a spoken and on-screen confirmation from the user. A model cannot confirm on the user's
behalf, and a scheduled job cannot carry a confirmation forward:

reboot, power off, Wi-Fi off, deleting anything, firewall changes, updates, restore, wipe.

## Never

No tool can change the boot partition, the bootloader partitions, `efs` or `sec_efs`, Isis backups,
Nemesis, Zeus's own allow-list or the audit log.

## Making small models reliable

- The tool name is constrained to a list of allowed names with a JSON schema grammar.
- At most five tools are offered per turn, picked by the request's intent first.
- The schema is also described in the prompt, because the model never sees the grammar itself.
- Command turns use `tool_choice=required`.

## Audit and the kill switch

- Saga logs every Zeus call. "What did you change today?" reads the log back.
- Nemesis is a separate root daemon that reads the volume keys directly:
  - Hold Volume Up and Volume Down for 2 seconds: Zeus is disabled, the microphone turns off and
    running actions are cancelled.
  - Undo: the same hold, then the PIN on screen.
  - Hold Volume Down while the phone starts: the AI services do not start at all.
