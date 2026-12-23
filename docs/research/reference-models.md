# Reference models (G2.4), checked 2026-12-23

Source: Hugging Face API (`/api/models/<repo>` and `/tree/main`) and the
base models' cards.

| Model | GGUF publisher | Licence | Gated | Card says |
| --- | --- | --- | --- | --- |
| `ibm-granite/granite-4.1-3b` | IBM (the model's author) | Apache-2.0 | no | "enhanced tool calling", OpenAI function schema |
| `HuggingFaceTB/SmolLM3-3B` | `ggml-org` (llama.cpp's maintainers) | Apache-2.0 | no | "supports tool calling" |

Apache-2.0 permits redistribution and testing. Revisions, sizes and
SHA-256 values are pinned in `models.json`; the checksums are the LFS
object IDs the API reports.

`llama-server` 1.2.0 has `--jinja` (chat-template tool calling) enabled by
default (`llama-server --help`).

## Running them locally

- On an 8 GB Apple M1, set `LLAMA_ARG_CTX_SIZE=4096`. Without it
  `llama-server` sizes the context from the model. The Mac restarted during
  an uncapped, CPU-only SmolLM3 run; the run is the likely cause, not a
  confirmed one.
- Before that restart, `llama-server` 1.2.0 aborted on every command with
  `ggml_metal_device_init: failed to create library`.
  `GGML_METAL_DEVICES=0` got it running on the CPU. The restart fixed Metal.

## Results, 2026-12-23 (pass bar 18/20)

- Granite 4.1 3B: 20/20, on the GPU with a 4096-token context.
- SmolLM3 3B: 0/20, same settings. No tool call came through on any prompt.
  Not investigated, so it could be the model, its chat template in
  `llama-server`, or the token limit.
