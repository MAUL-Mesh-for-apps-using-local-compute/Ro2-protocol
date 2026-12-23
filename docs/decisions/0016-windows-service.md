# 0016 — Windows service

## Context

G4.1 asks for a Windows service installer. A plain console program cannot be
registered as a service: it has to answer the service control manager.

## Decision

Use Microsoft's `windows-services` 0.101 (MIT OR Apache-2.0), whose API is
safe, and a PowerShell script for installation. The service runs as
LocalService; data is in `%ProgramData%\maul` with a restricted ACL; the
installer adds an inbound firewall rule for private and domain networks.

## Alternatives

- `windows-service` (Mullvad): its macro expands `unsafe` into the calling
  crate, against the "no unsafe outside `maul-ffi`" rule.
- A scheduled task at logon: not a service, and stops at logoff.
- Running as SYSTEM: far more privilege than a network-facing hub needs.

## Consequences

A model file or `llama-server` named in the config must be readable by
LocalService.
