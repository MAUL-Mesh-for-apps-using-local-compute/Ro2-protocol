# Security: what is and isn't protected

The full threat model is `ARCHITECTURE.md` §11. This is what the reference
implementation does today. It has had no independent review.

| Threat | Today |
| --- | --- |
| Eavesdropping, including by a relay | Encrypted end to end. A relay sees who talks, when and how much |
| Impersonating a device | The node key must match a certificate signed by the owner |
| Lost or stolen device | Revoke it on the hub. Passes last a year otherwise |
| Stolen keys | **Keys are software keys.** The CLI stores them in files only you can read; Android encrypts them with the Keystore; Swift and Python leave storage to your app |
| Malicious app on a paired device | **Per-app passes and limits are not built** |
| Guest access | **No way to invite a guest is built**, though the hub library enforces guest limits |
| Model server exposure | Loopback only |
| Local web API | Off by default; loopback and a token |
| Prompt injection through tool output | **No SDK helpers yet** |
| Content in logs | The reference code logs no prompts or output |

Report problems as described in [`SECURITY.md`](../../SECURITY.md).

## Local discovery

A hub announces its name and node ID by mDNS to everyone on the local
network. Neither is secret, and neither grants access; turn it off with
`maul hub start --no-advertise`. A listener cannot tell a true announcement
from a false one until it connects.

