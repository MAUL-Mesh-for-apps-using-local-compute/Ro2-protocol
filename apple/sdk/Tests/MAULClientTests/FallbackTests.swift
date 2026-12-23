import MAULClient
import MAULTesting
import Testing

private func collect(_ source: some ReplySource) async throws -> [Delta] {
    var deltas: [Delta] = []
    for try await delta in source.respond(messages: [], options: .init()) {
        deltas.append(delta)
    }
    return deltas
}

@Test func simulatedHubStreams() async throws {
    let deltas = try await collect(SimulatedHub(.reply(["a", "b"])))
    #expect(deltas.compactMap(\.content) == ["a", "b"])
}

@Test func simulatedHubAsksForATool() async throws {
    let deltas = try await collect(
        SimulatedHub(.toolCall(name: "get_weather", argumentsJSON: "{}")))
    #expect(deltas.first?.toolCallsJSON?.contains("get_weather") == true)
}

@Test func fallsBackAfterARefusal() async throws {
    let source = FallbackSource([
        SimulatedHub(.refuse(code: "quota_exceeded")), SimulatedHub(.reply(["second"])),
    ])
    #expect(try await collect(source).compactMap(\.content) == ["second"])
}

@Test func fallsBackWhenTheFirstHubHangs() async throws {
    let source = FallbackSource(
        [SimulatedHub(.hang), SimulatedHub(.reply(["second"]))],
        firstDeltaTimeout: .milliseconds(100))
    #expect(try await collect(source).compactMap(\.content) == ["second"])
}

@Test func unauthorizedDoesNotFallBack() async {
    let source = FallbackSource([
        SimulatedHub(.refuse(code: "unauthorized")), SimulatedHub(.reply(["second"])),
    ])
    await #expect(throws: MAULError.self) { try await collect(source) }
}

@Test func reportsWhenEverySourceFails() async {
    let source = FallbackSource([SimulatedHub(.refuse(code: "timeout"))])
    await #expect(throws: FallbackError.self) { try await collect(source) }
}
