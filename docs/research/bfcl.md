# Berkeley Function Calling Leaderboard data (checked 2026-12-24)

- `huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard`,
  licence `apache-2.0` (dataset card, via the Hugging Face API), revision
  `61fc0608cfd831fcfbbaa676ebdfef0ed963eeda`.
- JSON lines: `id`, `question` (list of turns, each a message list),
  `function` (schemas using the types `dict`, `float`, `tuple`).
- `possible_answer/<same name>`: `ground_truth` as
  `[{function: {parameter: [accepted values]}}]`; `""` means optional.
- v3 files used: simple (399), multiple (199), irrelevance (239, no answers).
