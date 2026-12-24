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

## For a program that runs the hub

Set `"exit_with_stdin": true` and keep the hub's standard input open; it stops
when your program does. `web-url` holds the address and token. Send the token
as `Authorization: Bearer <token>`:

| Request | Body | Reply |
| --- | --- | --- |
| `GET /api/status` | | `ready`, the `request` waiting for an answer, `devices` with their `usage` |
| `POST /api/invite` | `{"guest": {"name", "requests_per_day", "minutes_per_day", "days", "tools"}}`, or `{}` for your own device | `link` |
| `POST /api/answer` | `{"device_id", "allow"}` | `{}` |
| `POST /api/revoke` | `{"device_id"}` | `{}` |

Failures return an `error` message.

On Windows, from an Administrator PowerShell in the repository:

```powershell
cargo build --release -p maul-hubd
.\hubd\install\windows.ps1 -Binary .\target\release\maul-hubd.exe
```

The service runs as LocalService with its data and config in
`%ProgramData%\maul`; a model or `llama_server` you name there must be
readable by LocalService. The installer allows inbound connections on private
and domain networks. Remove it with `windows.ps1 -Uninstall`.
