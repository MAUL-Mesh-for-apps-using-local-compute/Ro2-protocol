import Foundation
import MAULClient

/// A stand-in hub for app tests: no network, no model.
///
///     let hub = SimulatedHub(.reply(["Hel", "lo"]))
///     for try await delta in hub.respond(messages: [], options: .init()) {
///         print(delta.content ?? "")
///     }
public struct SimulatedHub: ReplySource {
    /// What the hub does with every request.
    public enum Behaviour: Sendable {
        /// Streams these pieces of text.
        case reply([String])
        /// Asks the app to call a tool.
        case toolCall(name: String, argumentsJSON: String)
        /// Refuses with a protocol error code, such as `quota_exceeded`.
        case refuse(code: String)
        /// Never answers.
        case hang
    }

    private let behaviour: Behaviour

    /// Creates a hub that always does `behaviour`.
    public init(_ behaviour: Behaviour) {
        self.behaviour = behaviour
    }

    public func respond(
        messages: [Message],
        options: RespondOptions
    ) -> AsyncThrowingStream<Delta, Error> {
        AsyncThrowingStream { continuation in
            switch behaviour {
            case .reply(let pieces):
                for piece in pieces { continuation.yield(Delta(content: piece)) }
                continuation.finish()
            case .toolCall(let name, let arguments):
                let call: [String: Any] = [
                    "index": 0, "id": "call_0", "type": "function",
                    "function": ["name": name, "arguments": arguments],
                ]
                continuation.yield(Delta(toolCallsJSON: Self.json([call])))
                continuation.finish()
            case .refuse(let code):
                continuation.finish(
                    throwing: MAULError.Refused(code: code, reason: "simulated"))
            case .hang:
                break
            }
        }
    }

    private static func json(_ value: Any) -> String? {
        guard let data = try? JSONSerialization.data(withJSONObject: value) else { return nil }
        return String(decoding: data, as: UTF8.self)
    }
}
