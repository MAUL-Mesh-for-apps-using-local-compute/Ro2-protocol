# 0021: The hub sets the model's limits and reports its real name

## Context
The hub promised 8,192 tokens of context and the model name `reference-model`
whatever it served. With `llama-server`'s defaults four slots share one pool,
so no request was guaranteed that context.

## Decision
- The hub passes `--ctx-size context*parallel --parallel parallel`, with
  `--context 8192` and `--parallel 1` by default.
- Apps see the model file's name without `.gguf`; `auto` still works. Passes
  do not restrict models (`model_allow` is unset), so authorization is unchanged.
- `llama-server` gets a free loopback port, and may stay silent for 10 minutes.

## Alternatives
Leaving `llama-server` to fit its own limits: the hub could not say what it
offers. Several requests at once by default: multiplies memory on small Macs.

## Consequences
Requests queue one behind another unless `--parallel` is raised. Choosing or
recommending a model by machine stays out of this repository (ADR 0005).
