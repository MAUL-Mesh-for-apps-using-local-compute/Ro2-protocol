# Local engines

Checked 2026-12-24 in their documentation.

- **Ollama** ([API](https://docs.ollama.com/api/openai-compatibility)):
  `http://localhost:11434/v1/`; lists models, streams, supports tools, ignores
  any key. Context defaults to 4k under 24 GiB of VRAM
  ([context length](https://docs.ollama.com/context-length)); set it with
  `OLLAMA_CONTEXT_LENGTH`. What happens to longer chat prompts is not stated.
  A signed-in local server also offers cloud models such as `gemma4:cloud`
  ([cloud](https://docs.ollama.com/cloud)); `OLLAMA_NO_CLOUD=1` disables them.
- **LM Studio** ([API](https://lmstudio.ai/docs/developer/openai-compat)):
  `http://localhost:1234/v1`; the model list may include every downloaded model.
- **exo** ([API](https://github.com/exo-explore/exo/blob/main/docs/api.md)):
  `http://localhost:52415`; a model needs a running instance first.

Run by hand: `scripts/engine-test.sh` with `RO2_TOOL_CALL=1` against
`llama-server` 1.2.0 and Granite 4.1 3B on an 8 GB M1.
