# maul (JavaScript)

Client for a Rule of Two hub's local OpenAI-compatible endpoint. No
dependencies. Not on npm yet.

```sh
cargo run -p maul -- init
cargo run -p maul -- hub start --http-port 0

# in another terminal
node js/examples/chat.mjs
```

The endpoint is on `127.0.0.1` only. Browsers cannot call it yet (no CORS),
and talking to the mesh from Node is not built yet.
