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
2. After the wake phrase it records until 0.8 s of silence. It gives up after 5 s with no speech
   and cuts the question at 15 s. The last 3 s before the detection are kept, because the spotter
   reports the phrase a moment after it was said.
3. Only the speech segments (Silero VAD) go to Moonshine tiny. Moonshine returns nothing when a
   second or more of silence comes first.
4. It asks Hermes (`/v1/chat/completions`, at most 120 tokens, thinking off) and reads the answer
   with Piper through `pacat`. A leading "Hey Pantheon," (any name) is dropped from the question first. The microphone is closed while it speaks, so it does not answer
   itself.

Settings are in `/etc/pantheon/thoth.conf`: `SOURCE` and `SINK` (PulseAudio names, set by each
phone's overlay), `HERMES`, `MODEL` and `MODELS`. `THOTH_DEBUG=1` logs the microphone level every
2 s and saves each question to `/tmp/thoth-question.wav`.

The models are in `/userdata/pantheon/voice`, copied by hand for now:

| Path | From |
|---|---|
| `kws/{encoder,decoder,joiner}.onnx`, `kws/tokens.txt` | the gigaspeech 3.3M keyword model (int8 encoder and joiner) |
| `kws/wake.txt` | `▁HE Y ▁P ANT HE ON :2.0 #0.15 @HEY_PANTHEON` |
| `stt/` | Moonshine tiny en int8, file names unchanged |
| `tts/model.onnx`, `tts/tokens.txt`, `tts/espeak-ng-data` | Piper `en_US-lessac-medium` |
| `silero_vad.onnx` | Silero VAD v5 |

The wake phrase is written in the keyword model's BPE pieces (from its `bpe.model`). At the
default boost and threshold, "Hey Pantheon" was not detected; with `:2.0 #0.15` it was, and it
stayed silent on six clips without it, one of which says "Pantheon" alone.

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

Measured through `pantheon-thoth.service`, six turns in a row, each heard and answered. The
service used 316 MiB. The transcript keeps "Hey Pantheon"; Thoth drops it before asking, because
the 0.8B model otherwise answered the name ("Ah, Pantheon? Wait, you don't exist...").

The daemon is ready 17 s after it starts, most of it loading the four models. In the speaker to
microphone tests, the wake phrase was missed a few times; the same clip came in at very different
levels (peaks from 0.05 to 0.6). A person speaking to the phone has not been tested yet.

## Next

- A test with a person speaking, at a distance and with noise.
- Voice models in the Mimir catalog with pinned hashes, like the language models.
- The wake phrase from the name chosen in Gaia, encoded with the model's BPE.
