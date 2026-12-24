# 0022: The hub can serve an engine that is already running

## Context
The hub could only start `llama-server` with a model file. Many people already
run Ollama or LM Studio, which speak the same API.

## Decision
`--engine-url` and `--engine-model` point the hub at an OpenAI-compatible
server. The hub neither starts nor stops it.
- Plain HTTP to a loopback address only, ignoring proxy settings and redirects,
  so "backends on loopback only" (ARCHITECTURE §11) still holds.
- The model is named by the operator, or is the engine's only one. The hub does
  not choose or recommend (ADR 0005).
- Models named as Ollama cloud models are refused. This goes by name; it cannot
  detect an engine that forwards prompts some other way.
- A model named by its file path is shown to devices by file name only.
- The engine's key comes from `MAUL_ENGINE_KEY`, never an argument.

## Alternatives
Detecting engines automatically: convenient, but a guess about what to expose.
Splitting models across machines here: exo and llama.cpp already do it.

## Consequences
The hub cannot set or check the engine's context, so it advertises what the
operator states, 4096 by default.
