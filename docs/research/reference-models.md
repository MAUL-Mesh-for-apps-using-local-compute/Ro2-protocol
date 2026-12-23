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
