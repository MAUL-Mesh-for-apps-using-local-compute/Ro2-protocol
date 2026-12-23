# Concepts

- **Hub** (master): a computer that serves a model to your other devices.
- **Device** (apprentice): a phone, laptop or script that sends it work.
- **Pairing:** the hub shows a link or QR code with a one-time code, valid
  five minutes. You approve the new device at the hub.
- **Owner:** the key that says which devices are yours.
- **Pass:** a signed token the hub issues at pairing. It expires, carries
  limits, and can be revoked: `maul hub devices`, then `maul hub revoke <id>`.
- **Relay:** a server that forwards encrypted traffic when two devices cannot
  connect directly. This project runs none; `maul hub start --relay <url>`
  uses one you choose.
- **Step:** one request, with metadata (kind, size, privacy) that the router
  uses to choose where it runs.
