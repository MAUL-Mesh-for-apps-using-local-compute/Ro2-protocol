# Swift

Needs Xcode and Rust. There is no published download yet.

```sh
git clone https://github.com/MAUL-Mesh-for-apps-using-local-compute/Ro2-protocol.git
Ro2-protocol/scripts/build-xcframework.sh
```

Add `Ro2-protocol/apple/sdk` to your app as a local package, and use the
`MAULClient` library:

```swift
import MAULClient

let client = MAULClient(displayName: "My iPhone", kind: .ios)
try await client.pair(link: linkFromTheHubsQrCode)
keychain.save(client.exportState())  // holds private keys

for try await delta in client.respond(messages: [Message(role: .user, content: "Hi")]) {
    print(delta.content ?? "", terminator: "")
}
```

`MAULTesting` has `SimulatedHub` for tests without a hub, and
`FallbackSource` tries several sources in order. Not yet tried on a phone.
