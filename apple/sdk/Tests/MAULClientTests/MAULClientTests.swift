import Foundation
import Testing

@testable import MAULClient

@Test func stateSurvivesRestore() throws {
    let client = MAULClient(displayName: "Test", kind: .macos)
    let restored = try MAULClient(restoring: client.exportState())
    #expect(restored.exportState() == client.exportState())
    #expect(restored.hubName == nil)
}

@Test func respondingUnpairedThrows() async {
    let client = MAULClient(displayName: "Test", kind: .macos)
    await #expect(throws: MAULError.self) {
        for try await _ in client.respond(messages: [Message(role: .user, content: "hi")]) {}
    }
}

/// Set by `scripts/swift-test.sh`, which runs a real hub in echo mode.
private let link = ProcessInfo.processInfo.environment["MAUL_TEST_LINK"]

@Test(.enabled(if: link != nil)) func pairsAndStreamsFromARealHub() async throws {
    let client = MAULClient(displayName: "Swift test", kind: .macos)
    try await client.pair(link: #require(link))
    #expect(client.hubName == "Swift test hub")

    var reply = ""
    for try await delta in client.respond(messages: [Message(role: .user, content: "ping")]) {
        reply += delta.content ?? ""
    }
    #expect(reply.contains("ping"))
}
