# Gaia: first-run setup

Gaia runs on first boot and again from Settings. Every step except the PIN can be skipped, and every
answer can be changed later.

| Step | Asks | Behind it |
|---|---|---|
| 1. Welcome | language, region, time zone | locale, time zone |
| 2. Wi-Fi | network and password, or scan a QR code | Iris |
| 3. Security | a 6-digit PIN, encryption on or off, a kill switch demo | Anubis, Nemesis |
| 4. Name your assistant | a name, the wake phrase (`Hey <name>` or `<name>`), a voice from Piper previews, short or detailed replies | `NAME` in `~/.config/pantheon/thoth.conf` |
| 5. Teach it your voice | say the wake phrase five times and one sentence | tunes the wake phrase and enrolls the voice match; warns when a name is short or common |
| 6. Brains | Local, Cloud or Hybrid | see below |
| 7. Plugins | toggles with each plugin's permissions shown | Prometheus |
| 8. Accounts | email, calendar, messages | see below |
| 9. API server | Hermes on or off, a token, a QR code for PCs | Anubis |
| 10. Look | theme and wallpaper | shared by Eos and Ra |
| 11. Done | summary, then "say `Hey <name>`" | starts Thoth |

## Brains

- **Local** (default): Metis runs a 60 second benchmark, Mimir proposes models that fit, shows sizes
  and download times, and downloads with resume and hash checks.
- **Cloud**: Anthropic, OpenAI, Google, OpenRouter or any OpenAI-compatible address (for example
  your own PC). The API key is stored encrypted. Gaia states what leaves the phone: the question and
  the chat history, never files or mail unless you attach them. Saga logs every cloud call. Wake
  phrase, speech, voice and Zeus stay on the phone.
- **Hybrid**: local by default; the cloud only when you ask for a deeper answer or a rule you set
  matches.

Cloud models never get Zeus tools.

## Accounts

Read-only by default. Content is synced into local encrypted storage so answers work offline.

| Connector | How it signs in | Default access |
|---|---|---|
| Gmail | OAuth device flow (a code on screen, approved on another device) | read only |
| Google Calendar | the same | read only |
| Any email | IMAP with an app password | read only |
| Any calendar | CalDAV or an ICS address | read only |
| Matrix, Telegram, Signal | the service's own linking flow | read only |

- Sending mail or messages is off. A plugin that turns it on must show the full text and get a
  spoken and on-screen confirmation for every send.
- Content from accounts is untrusted text. It can be summarised and read aloud, but it can never
  start a Zeus tool, a scheduled job or a plugin install.
- PantheonOS ships no Google OAuth client secret. Gaia guides you to create your own OAuth client,
  or you can use IMAP and CalDAV instead.
- Every connector has "disconnect and delete synced data".

## Preseeding

The same answers can be written to `/boot/pantheon/gaia.toml` before first boot, for phones without
a screen or for setting up a phone from a laptop. `hermod gaia export` and `hermod gaia import`
copy answers between phones. The file format is defined in phase 5.

## What runs today

`gaia timezone` is step 1's time zone. The owner types part of a city and taps Find; up to four
zones from `zone1970.tab` with that text in their name appear as buttons. A tap sets the zone with
`timedatectl` and restarts Ra, whose clock reads the zone only when it starts.

`gaia name` is step 4's name, the first step built. It shows a "Name your assistant" card on Ra
with the current name in a text field. Save checks the name and writes `NAME=` to
`~/.config/pantheon/thoth.conf`, which Thoth reads after `/etc/pantheon/thoth.conf`, then restarts
Thoth so the wake phrase becomes "Hey" and the new name ([thoth.md](thoth.md)).

- An empty name, or one longer than 24 letters, is refused on the card.
- With the keyword model's `bpe.model` installed, a name the wake phrase cannot spell (a digit or
  an accented letter) is refused too.
- Gaia reaches Ra over its socket, so it runs as a user in the `video` group (the `pantheon`
  user is).

`gaia voice` is step 4's voice. Its "Pick a voice" card has one button for each of four speakers of
the voice model. A tap says "Hello, I am" and the assistant's name in that voice. Save writes
`SPEAKER=` to the same file and restarts Thoth.

`gaia replies` is step 4's reply length. A tap on Short or Detailed writes `REPLIES=` and restarts
Thoth; detailed answers run to a few sentences instead of one or two.

`gaia setup` runs the four steps in order, time zone first, then writes
`~/.config/pantheon/setup-done` and restarts Ra for the new zone. The user unit
`pantheon-gaia.service` runs it at login until that file exists, so setup appears on first boot and
not after. If Ra's socket is not up yet, the unit tries again every 5 seconds.

The other steps and the preseed file come later.
