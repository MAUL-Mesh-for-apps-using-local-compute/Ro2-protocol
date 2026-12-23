# maul (JavaScript)

Client for a Rule of Two hub's local OpenAI-compatible endpoint. No
dependencies. Not on npm yet.

```sh
cargo run -p maul -- init
cargo run -p maul -- hub start --http-port 0

# in another terminal
node js/examples/chat.mjs
```

## Reaching a hub on another machine (Node)

Pair this device once, then `meshClient` runs `maul serve` for you and sends
requests to the hub over the encrypted mesh:

```sh
maul init && maul pair '<link the hub showed>'
```

```js
import { meshClient } from "maul/node";

const client = await meshClient(); // { command: "/path/to/maul" } if not on PATH
for await (const delta of client.respond([{ role: "user", content: "Hi" }])) {
  process.stdout.write(delta.content ?? "");
}
await client.close();
```

The endpoint is on `127.0.0.1` only. Browsers cannot call it yet (no CORS).
