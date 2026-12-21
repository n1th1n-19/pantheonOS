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

## Next

- A Thoth service that keeps the keyword spotter listening on the microphone, then records the
  question, transcribes it with Moonshine tiny, asks Athena through Hermes, and speaks the answer.
- Custom wake phrases from the name chosen in Gaia (keyword files are built from text).
- Models in the Mimir catalog with pinned hashes, like the language models.
