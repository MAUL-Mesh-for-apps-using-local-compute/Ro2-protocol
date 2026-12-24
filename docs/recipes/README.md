# Using a hub from your tools

A hub can serve an OpenAI-compatible API to programs on the same machine:

```sh
maul hub start --http-port 8765 --model /path/to/model.gguf
```

The URL and token are in `~/.maul/local-endpoint` (two lines). The token
changes every time the hub starts.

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
- Tool calls pass through to `llama-server`, but have not been run through
  this API with a real model.
