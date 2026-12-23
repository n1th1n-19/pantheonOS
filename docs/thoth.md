# Thoth: voice

Thoth gives the assistant ears and a voice: a wake phrase, speech to text and text to speech, all on
the phone. It uses [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache-2.0), one runtime
for all three jobs.

## Build

`thoth/build.sh` cross-builds three sherpa-onnx programs for arm64 in a `debian:trixie` container
at the commit pinned in `thoth/sherpa.lock`, and packages them as
`pantheon-thoth_<version>_arm64.deb` in `/usr/lib/pantheon/thoth/`:

| Program | Job |
|---|---|
| `sherpa-onnx-offline` | speech to text |
| `sherpa-onnx-offline-tts` | text to speech |
| `sherpa-onnx-keyword-spotter` | wake phrase |

```sh
thoth/build.sh             # about 10 minutes, capped at 6 CPUs and 6 GB of memory
thoth/build.sh --dry-run   # print the container command
```

The programs are linked fully static (`-static`). The root filesystem is armhf and has no arm64 C
library; sherpa-onnx's own "static" release still needs `/lib/ld-linux-aarch64.so.1` and glibc, so
it does not run on the phone.

The pin is v1.13.8, the last 1.x release. Version 2.0 removed espeak-ng; Piper voices then need a
lexicon, and words missing from it are skipped without a sound. On the F13, "Pantheon runs on an
Exynos chip" came out without "Exynos" from 2.0.4 and with it from 1.13.8.

## Measured on the F13 (2026-12-21)

Models in `/userdata/pantheon/spike`, 4 threads unless noted. RTF is processing time divided by
audio length; below 1 is faster than real time. Peak memory is `VmHWM` of the process.

**Speech to text** (two clips: the TTS output of a 3.7 s sentence, and a 6.6 s audiobook clip):

| Model | RTF | Peak memory | Transcripts |
|---|---|---|---|
| Moonshine tiny en int8 | 0.136 | 207 MiB | both exact |
| Moonshine base en int8 | 0.234 | 409 MiB | both exact |
| SenseVoice int8 (2025-09-09) | 0.337 | 449 MiB | misspelt words ("RNNING", "SUALLED QARTER") |

Moonshine tiny is the default: it was right on both clips at half the cost of base.

**Text to speech** (Piper `en_US-lessac-medium`, v1.13.8): RTF 0.36 to 0.39, peak 132 to 145 MiB.
Moonshine tiny transcribed the spoken sentence back word for word.

**Wake phrase** (`sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01`, int8, 1 thread): found all
three test keywords in the two test clips, RTF 0.19, peak 45 MiB. The whole run took 7.4 s for a
6.6 s clip, of which decoding was 1.3 s. The `-mobile` export of the same model crashes in
onnxruntime on the last part of a clip (`cannot be reshaped`), with 2.0.4 and 1.13.8 alike, so it is
not used.

## The daemon

`thoth` (`crates/thoth`, in the same package as `/usr/bin/thoth`) runs as the user service
`pantheon-thoth.service`, next to PulseAudio:

1. It reads the microphone through `parec` and feeds the keyword spotter.
2. At the wake phrase it sends Hermes a one-token request with the same system prompt, so the
   language model loads while the question is spoken (Athena unloads it after 5 idle minutes).
   After the wake phrase it records until 0.8 s of silence. It gives up after 5 s with no speech
   and cuts the question at 15 s. The last 3 s before the detection are kept, because the spotter
   reports the phrase a moment after it was said.
3. Only the speech segments (Silero VAD) go to Moonshine tiny. Moonshine returns nothing when a
   second or more of silence comes first.
4. It asks Hermes (`/v1/chat/completions`, at most 120 tokens, thinking off) and reads the answer
   with Piper through `pacat`. A leading "Hey Pantheon," (any name) is dropped from the
   question first. The microphone is closed while it speaks, so it does not answer itself.
5. From the wake phrase until the answer is spoken, a card on Ra shows "Listening", then the
   question with "Thinking", then the question and the answer. Thoth sends it over Ra's socket
   (`$RA_SOCKET`, default `/run/ra/ra.sock`) and hangs up after speaking, which
   removes the card. Without Ra it only speaks.

Settings are in `/etc/pantheon/thoth.conf`:

| Key | Default | Meaning |
|---|---|---|
| `SOURCE`, `SINK` | PulseAudio's defaults | microphone and speaker; each phone's overlay names its own |
| `HERMES` | `http://127.0.0.1:8081` | where to ask |
| `MODEL` | `qwen3.5-0.8b` | catalog id of the language model |
| `MODELS` | `/userdata/pantheon/voice` | the voice models |
| `WAKE` | "Hey" and `NAME` | wake phrase, in the keyword model's pieces |
| `SPEAKER` | `100` | speaker number in the voice model |
| `REPLIES` | `short` | `detailed` for answers of a few sentences instead of one or two |
| `NAME` | `Pantheon` | the assistant's name, given to the language model |

To rename the assistant, run `gaia name` ([onboarding.md](onboarding.md)) or set `NAME`. Thoth
reads `~/.config/pantheon/thoth.conf` after `/etc/pantheon/thoth.conf`, so the owner's settings
win. Without `WAKE`, Thoth spells "Hey" and the name with the keyword model's `bpe.model` and logs
the phrase at start (`thoth: wake phrase ▁HE Y ▁ Z ER O :2.0 #0.15 @HEY_ZERO`). It picks the split
with the best total score, as sentencepiece does; for 15 names it gave the same pieces as
sentencepiece. A name the pieces cannot spell, such as one with a digit or an accented letter,
falls back to "Hey Pantheon".

`THOTH_DEBUG=1` logs the microphone level every 2 s and saves each question to
`/tmp/thoth-question.wav`.

The wake phrase is written in the keyword model's BPE pieces (from its `bpe.model`). At the
default boost and threshold, "Hey Pantheon" was not detected; with `:2.0 #0.15` it was, and it
stayed silent on six clips without it, one of which says "Pantheon" alone.

### Voice models

Mimir's catalog has one voice model per job (`mimir list`). Each is one sherpa-onnx release file,
pinned by its SHA-256, and `mimir pull` puts the files Thoth reads in
`/userdata/pantheon/voice/<job>/`:

```sh
for v in kws-gigaspeech-3.3m moonshine-tiny-en piper-libritts-r-medium silero-vad-v5; do
  mimir pull "$v"
done
systemctl --user restart pantheon-thoth
```

The four downloads are 198 MiB and take 228 MiB unpacked. Archives are unpacked with `tar` and
`bzip2`.

The voice is Piper's LibriTTS-R model (CC BY 4.0), speaker 100. Piper's lessac voice, used in the
first tests, was the clearest in a speech to text round trip, but the licence of its dataset
(Blizzard 2013) allows research use only. Of the permissive voices tried, LJSpeech (public domain)
was misheard more often ("capital looks, Bane"); LibriTTS-R speakers 10 and 100 came out best of
0, 10, 50 and 100. All ran at RTF 0.35 to 0.39.

Thoth asks Hermes with its own token, from `~/.config/pantheon/hermes-token` (mode 600), which is
also a line in `/etc/pantheon/hermes-tokens`.

### Measured on the F13

A spoken "Hey Pantheon. What is the capital of Spain?" was played through the phone's speaker
and picked up by its own microphone:

| Step | Time after the question ended |
|---|---|
| question as text | 0.4 s |
| answer text, model loaded | 1.1 to 1.5 s |
| answer text, model loading first | 7.3 s |
| answer spoken to the end | 3.7 to 4.2 s with the model loaded |

Measured through `pantheon-thoth.service`, six turns in a row with the lessac voice and three
with the LibriTTS-R voice and the models from `mimir pull`, each heard and answered. The
service used 316 MiB. The transcript keeps "Hey Pantheon"; Thoth drops it before asking, because
the 0.8B model otherwise answered the name ("Ah, Pantheon? Wait, you don't exist...").

The daemon is ready 17 s after it starts, most of it loading the four models. In the speaker to
microphone tests, the wake phrase was missed a few times; the same clip came in at very different
levels (peaks from 0.05 to 0.6). A person speaking to the phone has not been tested yet.

## Next

- A test with a person speaking, at a distance and with noise.
- Gaia writing `NAME` from the "Name your assistant" step.
