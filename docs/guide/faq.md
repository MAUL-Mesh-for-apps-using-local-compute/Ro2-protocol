# FAQ

**Is this a product?** No. It is a protocol, a reference implementation and
small client libraries.

**Does anything go to a cloud?** Not unless you configure it: a relay, or a
fallback provider in your own app.

**Which models work?** Whatever `llama-server` loads. The one tested for tool
calling is listed in `models.json`.

**Can a phone be a hub?** No. Phones suspend background apps.

**Does it work away from home?** With a relay you choose. Not yet tested
between two physical machines.

**Is it published to package registries?** Not yet.
