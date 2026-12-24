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

Also `context` (tokens per request, default 8192), `parallel` (requests at
once, default 1), `home`, `llama_server`,
`engine_url` and `engine_model` (instead of `model`; see
[the recipes](../docs/recipes/README.md)) and `advertise` (false stops the hub announcing
itself on the local network). On Linux, see
[`install/maul-hubd.service`](install/maul-hubd.service).

On Windows, from an Administrator PowerShell in the repository:

```powershell
cargo build --release -p maul-hubd
.\hubd\install\windows.ps1 -Binary .\target\release\maul-hubd.exe
```

The service runs as LocalService with its data and config in
`%ProgramData%\maul`; a model or `llama_server` you name there must be
readable by LocalService. The installer allows inbound connections on private
and domain networks. Remove it with `windows.ps1 -Uninstall`.
