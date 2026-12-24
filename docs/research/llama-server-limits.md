# llama-server limits and errors

Checked 2026-12-24 against `llama-server` 1.2.0 (build 13368) from Homebrew:
`--help`, and a run of Granite 4.1 3B Q4_K_M on an 8 GB M1.

- `-c/--ctx-size` defaults to the model's own; `-np/--parallel` defaults to
  automatic, and slots share one context pool. `-fit` (on by default) lowers
  unset values to fit memory.
- A prompt over the context gets HTTP 400 with `exceed_context_size` in the
  body (observed through the hub's mapping, about 15,000 tokens against 8,192).
- About 6,000 prompt tokens took about 31 s before the reply on this machine.
- With `--ctx-size 8192 --parallel 1` the system reported 19% memory free
  during the run, 59% before it.

`reqwest` 0.13.5's blocking client limits each read to 30 s by default
(`ClientBuilder::timeout` documentation).
