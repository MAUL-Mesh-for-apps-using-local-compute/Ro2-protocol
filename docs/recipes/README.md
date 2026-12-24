# Using a hub from your tools

A hub can serve an OpenAI-compatible API to programs on the same machine:

```sh
maul hub start --http-port 8765 --model /path/to/model.gguf
```

The URL and token are in `~/.maul/local-endpoint` (two lines). The token
stays the same across restarts; delete the file and restart for a new one.

## Serving a model you already run

The hub can use an OpenAI-compatible server on the same machine instead of
starting `llama-server`:

```sh
maul hub start --engine-url http://127.0.0.1:11434/v1 --engine-model llama3.2:3b
```

| Engine | URL | Tested |
| --- | --- | --- |
| Ollama | `http://127.0.0.1:11434/v1` | in CI |
| llama.cpp (`llama-server`) | the port you gave it | by hand |
| LM Studio | `http://127.0.0.1:1234/v1` | no |
| exo | `http://127.0.0.1:52415/v1` | no |

- The engine must be on this machine. If it needs a key, set `MAUL_ENGINE_KEY`.
- `--context` tells devices how much context the engine allows; it does not
  change the engine. The default is 4096. For Ollama, raise both this and
  `OLLAMA_CONTEXT_LENGTH`.
- Ollama's cloud models are refused by name, because prompts would leave the
  machine. `OLLAMA_NO_CLOUD=1` turns them off in Ollama itself.
- The hub does not protect the engine's own port. Keep it on loopback.

## Letting someone else use your hub

While the hub runs:

```sh
maul hub invite Asha --requests-per-day 50 --minutes-per-day 30 --days 14
```

Send Asha the link it prints within 5 minutes, then allow the request on the
hub. `maul hub devices` shows what each device used, never what was asked.
`maul hub revoke <device id>` ends access, including a reply in progress.

- Days start at midnight UTC. One guest's reply runs at a time unless the hub
  has `--parallel` 3 or more; the others wait up to two minutes.
- Guests cannot use tools unless you add `--tools`, which coding agents need.
  Tools run on the guest's machine, not on yours.
- The guest must be able to reach the hub: the same network, or a relay
  (`--relay`).
- Pairing changes the guest's identity. Someone who runs a hub of their own
  should use another folder: `maul --home ~/.maul-asha pair '<link>'`.

## Scripts (tested)

[`openai-sdk.py`](openai-sdk.py) uses the official `openai` Python package.
`scripts/recipes-test.sh` runs it against a real hub.

## Editors and agents (not tested)

Tools that accept an "OpenAI-compatible" provider should need only:

| Setting | Value |
| --- | --- |
| Base URL | the first line of `local-endpoint` |
| API key | the second line |
| Model | your model file's name without `.gguf`, or `auto` |

No particular editor has been tried. An MCP client that takes a model
provider uses the same settings; the hub is not an MCP server.

## Limits

- Same machine only; no CORS, so web pages cannot call it.
- Only `/v1/models` and `/v1/chat/completions`.
- Tool calls pass through to the model. One was run through this API with
  Granite 4.1 3B on `llama-server`; other models are untested.
