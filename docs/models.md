# Models

Defaults Mimir offers on a phone with 3 to 4 GB of memory. Sizes are for 4-bit quantised files.
Speed figures below were measured on the F13.

| Job | Default | Alternatives | Size | License | Training needed |
|---|---|---|---|---|---|
| Wake phrase, first pass | open-vocabulary keyword spotting in sherpa-onnx | a trained openWakeWord model | under 1 MB | Apache-2.0 | no (optional training gives better accuracy) |
| Wake phrase, second check | SenseVoice or Moonshine on the 2 second clip | Whisper tiny | 70 to 250 MB | Apache-2.0 / MIT | no |
| Voice match | sherpa-onnx speaker embedding | none | 10 to 30 MB | Apache-2.0 | no, the user enrolls on the phone |
| Speech to text | SenseVoice-small int8 or Moonshine v2 | Whisper base for other languages | 150 to 250 MB | Apache-2.0 / MIT | no |
| Text to speech | Piper medium voice | Kitten nano for the least memory | about 60 MB | GPL-3.0 | optional custom voice |
| Tool calling | FunctionGemma 270M fine-tuned on Zeus tools | Qwen3.5 2B with thinking on | about 300 MB | Gemma terms | yes, once (LoRA on Colab) |
| Chat, fast | LFM2.5 1.2B or Qwen3.5 0.8B (about 11 tokens/s on the F13) | LFM3 1.7B | 0.6 to 0.7 GB file, 1.3 GB loaded | LFM license (LFM2.5), Apache-2.0 (Qwen) | no |
| Chat, deep | Qwen3.5 2B (5 tokens/s) or Granite 4.2 3B (4 tokens/s) | SmolLM3 3B, Ministral 3 3B, Gemma 4 E2B | 2.0 to 2.7 GB loaded | Apache-2.0 | no |
| Vision | SmolVLM2 500M | Moondream 2, LFM2.5-VL-450M, Qwen3-VL 2B | about 0.6 GB | Apache-2.0 | no |
| Embeddings | EmbeddingGemma 300M or a bge-small model | none | 0.1 to 0.3 GB | per model | no |
| Text in images | PaddleOCR mobile | Tesseract, the vision model | 10 to 50 MB | Apache-2.0 | no |

## The catalog

The models above that run in llama.cpp are listed in `crates/mimir/catalog.toml`, each pinned to a
Hugging Face commit and a SHA-256. The `mimir` tool reads it:

```sh
mimir list                                  # id, job, size, license
mimir check granite-4.2-3b --ctx 4096       # fits in MemAvailable? exit 0 yes, 1 no, with the numbers
mimir url qwen3.5-2b                        # download address at the pinned commit
mimir verify qwen3.5-2b Qwen3.5-2B-Q4_0.gguf
sudo mimir pull qwen3.5-2b                  # download, verify, and restart Athena to serve it
```

`mimir pull` downloads with `curl` into `/userdata/pantheon/models/<id>/` (`--dir` for another
folder), so Athena serves the model under its catalog id. Each file goes to `<file>.part` first; a
broken download resumes on the next run, and a file that fails the hash check is deleted. A
model's vision projector goes into the same folder.

A model fits when its weights, its vision projector, the KV cache for the chosen context (q8_0 by
default) and llama.cpp's own buffers fit in `MemAvailable`. The buffer size was measured per model on
the F13 (443 to 793 MiB; most of it is the output buffer, which grows with the vocabulary); models
without a measurement get 800 MiB. The KV cache size comes from each model's attention layer count,
so hybrid models such as Qwen3.5 and LFM2.5, with 6 attention layers, need far less than Granite 4.2
3B with 40.

## Voice models

The catalog also lists the models Thoth needs, one per job: `kws-gigaspeech-3.3m` (wake phrase,
Apache-2.0), `moonshine-tiny-en` (speech to text, MIT), `piper-libritts-r-medium` (text to speech,
CC BY 4.0; its `espeak-ng-data` is GPL-3.0) and `silero-vad-v5` (voice activity, MIT). They are
sherpa-onnx release files pinned by SHA-256, and `mimir pull` places them in
`/userdata/pantheon/voice` ([thoth.md](thoth.md)).

## Measured speed on the F13

Measured on 2026-12-19 with `llama-server` (llama.cpp `79513e8`, built for `armv8.2-a+fp16`), the
Friday stack stopped, context 2048, one 61-token prompt and 128 generated tokens per model. These are
single runs at 71 to 73 °C, not sustained figures.

| Model | Threads | Prompt (tokens/s) | Generation (tokens/s) | Memory after load |
|---|---|---|---|---|
| Qwen3.5 0.8B Q4_0 | 8 | 60 | 11.7 | 1.24 GB |
| LFM2.5 1.2B Q4_0 | 8 | 41 | 11.4 | 1.30 GB |
| Qwen3.5 2B Q4_0 | 8 | 22 | 5.3 | 2.02 GB |
| Qwen3.5 2B Q4_0 | 6 | 18 | 4.7 | 2.02 GB |
| Qwen3.5 2B Q4_0 | 4 | 12 | 3.4 | 2.02 GB |
| Granite 4.2 3B Q4_0 | 8 | 11 | 4.0 | 2.70 GB |

- All eight cores help: the Exynos 850 has eight identical Cortex-A55 cores, so there are no slow
  cores to avoid.
- The cores (revision r0p1) have no dot-product instructions (`SDOT` exits with "Illegal
  instruction"), so llama.cpp's fastest ARM kernels do not apply.
- The 1 to 1.2B models answer at about 11 tokens per second, fast enough for spoken replies, so
  they are the default for voice. The 2 to 3B models suit answers where waiting a little is fine.

## How the wake phrase works

Phone assistants such as "Hey Siri" use small models in two passes. A tiny detector runs all the
time on a low-power chip, and a bigger checker runs only on the short clip it flags. Thoth does the
same on one CPU core, then checks the speaker's voice, and only then wakes the large models. Each
owner picks their assistant's name in Gaia; open-vocabulary spotting means no training is needed for
a new name.

## What gets trained, and where

Nothing is trained on the phone. Two optional artifacts come from notebooks in `training/`, to be
added in phase 4:

- `wakeword.ipynb`: trains an openWakeWord model for a chosen phrase from synthetic speech.
- `zeus-router.ipynb`: fine-tunes FunctionGemma on the Zeus tool list with a LoRA adapter.

## Licenses

Mimir shows each model's license before download and never bundles models into the OS image.
Models with restrictive terms (Gemma terms, the LFM license, Cactus Needle) are offered, not
defaulted.
