# maul-hubd

The reference hub as a background service.

```sh
cargo install --path hubd
maul-hubd                  # or: maul-hubd /path/to/config.json
```

Open the address in `~/.maul/web-url` (readable only by you) to see the
pairing link, allow or deny a device, and revoke one. A request left
unanswered for two minutes is refused.

Config file, every field optional:

```json
{ "name": "Office hub", "model": "/models/model.gguf", "http_port": 8765,
  "relay": null, "web_port": 8766 }
```

Also `home` and `llama_server`. On Linux, see
[`install/maul-hubd.service`](install/maul-hubd.service). **A Windows service
installer is not built yet.**
