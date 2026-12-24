# GPU backends

The hub runs models through `llama-server`, so GPU support comes from the
`llama.cpp` build you point it at. Nothing here is compiled into this repo.

| Hardware | Build |
| --- | --- |
| Apple silicon | Metal is on by default; `brew install llama.cpp` is enough |
| NVIDIA | Install the CUDA toolkit, then `cmake -B build -DGGML_CUDA=ON && cmake --build build --config Release` |
| Other GPUs | Vulkan headers and loader, then `cmake -B build -DGGML_VULKAN=ON -DCMAKE_BUILD_TYPE=Release && cmake --build build` |

```sh
maul hub start --model model.gguf --llama-server ./build/bin/llama-server
```

`llama-server` offloads as many layers as fit by default. To override, set
`LLAMA_ARG_N_GPU_LAYERS` (`0` for CPU only); the hub passes its environment
on. There is no MLX backend.
