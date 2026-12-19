# Models

Defaults Mimir offers on a phone with 3 to 4 GB of memory. Sizes are for 4-bit quantised files.
Speed figures come from published tests on similar Cortex-A55 hardware and are estimates for the F13
until Metis measures them on the phone.

| Job | Default | Alternatives | Size | License | Training needed |
|---|---|---|---|---|---|
| Wake phrase, first pass | open-vocabulary keyword spotting in sherpa-onnx | a trained openWakeWord model | under 1 MB | Apache-2.0 | no (optional training gives better accuracy) |
| Wake phrase, second check | SenseVoice or Moonshine on the 2 second clip | Whisper tiny | 70 to 250 MB | Apache-2.0 / MIT | no |
| Voice match | sherpa-onnx speaker embedding | none | 10 to 30 MB | Apache-2.0 | no, the user enrolls on the phone |
| Speech to text | SenseVoice-small int8 or Moonshine v2 | Whisper base for other languages | 150 to 250 MB | Apache-2.0 / MIT | no |
| Text to speech | Piper medium voice | Kitten nano for the least memory | about 60 MB | GPL-3.0 | optional custom voice |
| Tool calling | FunctionGemma 270M fine-tuned on Zeus tools | Qwen3.5 2B with thinking on | about 300 MB | Gemma terms | yes, once (LoRA on Colab) |
| Chat, fast | Qwen3.5 2B | LFM3 1.7B, Qwen3.5 0.8B | 1.3 to 1.6 GB | Apache-2.0 | no |
| Chat, deep | Granite 4.2 3B | SmolLM3 3B, Ministral 3 3B, Gemma 4 E2B | 2.0 to 2.4 GB | Apache-2.0 | no |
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
```

A model fits when its weights, its vision projector, the KV cache for the chosen context (q8_0 by
default) and 300 MiB for llama.cpp's buffers fit in `MemAvailable`. The KV cache size comes from each
model's attention layer count, so hybrid models such as Qwen3.5 and LFM2.5, with 6 attention layers,
need far less than Granite 4.2 3B with 40.

## Expected speed on the F13

Measured under Android in the Friday project: LFM2.5 1.2B generated about 5 tokens per second with
the CPU otherwise idle, and 2.3 to 3.8 while text to speech ran at the same time. Expect roughly half
that for 3B models. The F13's Cortex-A55 cores (revision r0p1) have no dot-product instructions (an
`SDOT` test exits with "Illegal instruction"), so llama.cpp's fastest ARM kernels do not apply and
builds for this phone use `armv8.2-a+fp16`. That is why the default chat model is the 1 to 2B one,
and 3B models are for answers where waiting is fine.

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
