import MAULClient
import SwiftUI

/// Shows nearby hubs. Paste a hub's pairing link, then send "Hello".
///
/// It keeps nothing: pairing is forgotten when the app quits. A real app
/// stores `exportState()` in the Keychain.
@main
struct SampleApp: App {
    var body: some Scene {
        WindowGroup { ContentView() }
    }
}

struct ContentView: View {
    #if os(macOS)
        private let client = MAULClient(displayName: "Sample", kind: .macos)
    #else
        private let client = MAULClient(displayName: "Sample", kind: .ios)
    #endif
    @State private var nearby: [NearbyHub] = []
    @State private var link = ""
    @State private var output = "Not paired"

    var body: some View {
        Form {
            let names = nearby.map(\.name).joined(separator: ", ")
            Text("Nearby hubs: \(names.isEmpty ? "none" : names)")
            TextField("maul://pair?...", text: $link)
            Button("Pair") {
                run {
                    try await client.pair(link: link)
                    output = "Paired with \(client.hubName ?? "a hub")"
                }
            }
            Button("Say hello") {
                run {
                    output = ""
                    let messages = [Message(role: .user, content: "Hello")]
                    for try await delta in client.respond(messages: messages) {
                        output += delta.content ?? ""
                    }
                }
            }
            Text(output)
        }
        .padding()
        .task {
            for await hubs in NearbyHub.browse() { nearby = hubs }
        }
    }

    private func run(_ action: @escaping @MainActor () async throws -> Void) {
        Task {
            do {
                try await action()
            } catch {
                output = String(describing: error)
            }
        }
    }
}
