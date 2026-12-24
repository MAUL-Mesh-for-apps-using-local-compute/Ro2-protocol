# llama.cpp GPU builds (checked 2026-12-24)

- Source: `github.com/ggml-org/llama.cpp`, `docs/build.md` on `master`: CUDA
  needs the CUDA toolkit and `-DGGML_CUDA=ON`; Vulkan needs headers and loader
  and `-DGGML_VULKAN=ON`; Metal is on by default on macOS.
- `llama-server --help` (version 1.2.0, build 13368):
  `-ngl/--n-gpu-layers` defaults to `auto`, env `LLAMA_ARG_N_GPU_LAYERS`.
