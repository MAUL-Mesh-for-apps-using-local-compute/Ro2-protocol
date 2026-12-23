# 0009: One reference model (Granite 4.1 3B)

## Context

G2.4 asks for "one or two" small instruct models with good tool calling,
each passing a 20-prompt smoke test (bar: 18/20, fixed before any run).
Granite 4.1 3B scored 20/20. SmolLM3 3B scored 0/20 with the same settings.

## Decision

`models.json` lists Granite only. The bar and the prompts are unchanged.

## Alternatives

- Debug SmolLM3. It needs repeated runs of a slow thinking model on the
  maintainer's 8 GB laptop, and one model already meets the gate.
- Try a third model. Same cost, and the gate does not require two.

## Consequences

The adapter is exercised against one chat template only. The SmolLM3
failure is unexplained, so it may hide an adapter or `llama-server` issue
with thinking models. Revisit if a thinking model is needed.
