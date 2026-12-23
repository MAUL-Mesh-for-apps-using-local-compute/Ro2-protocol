import Foundation
import MAULCore

/// What kind of device this is.
public typealias DeviceKind = MAULCore.DeviceKind

/// Why a call failed.
///
///     do { try await client.pair(link: link) }
///     catch MAULError.Unreachable(let reason) { print(reason) }
public typealias MAULError = MAULCore.MaulError

/// One chat message.
///
///     let message = Message(role: .user, content: "Hello")
public struct Message: Sendable, Encodable {
    /// Who wrote a message.
    public enum Role: String, Sendable, Encodable {
        case system, user, assistant
    }

    /// Who wrote it.
    public var role: Role
    /// Its text.
    public var content: String

    /// Creates a message.
    public init(role: Role, content: String) {
        self.role = role
        self.content = content
    }
}

/// Settings for one reply.
///
///     let options = RespondOptions(maxOutputTokens: 256)
public struct RespondOptions: Sendable {
    /// The most tokens the reply may use.
    public var maxOutputTokens: UInt32
    /// OpenAI `tools`, as a JSON array.
    public var toolsJSON: Data?

    /// Creates options.
    public init(maxOutputTokens: UInt32 = 512, toolsJSON: Data? = nil) {
        self.maxOutputTokens = maxOutputTokens
        self.toolsJSON = toolsJSON
    }
}

/// One piece of a streamed reply.
///
///     for try await delta in client.respond(messages: messages) {
///         print(delta.content ?? "", terminator: "")
///     }
public struct Delta: Sendable, Equatable {
    /// Reply text.
    public var content: String?
    /// A thinking model's reasoning text.
    public var reasoning: String?
    /// OpenAI `tool_calls` fragments, as a JSON array.
    public var toolCallsJSON: String?

    /// Creates a delta, for your own ``ReplySource``.
    public init(content: String? = nil, reasoning: String? = nil, toolCallsJSON: String? = nil) {
        self.content = content
        self.reasoning = reasoning
        self.toolCallsJSON = toolCallsJSON
    }
}

/// A device that can pair with a Rule of Two hub and ask it for replies.
///
///     let client = MAULClient(displayName: "My iPhone", kind: .ios)
///     try await client.pair(link: scannedLink)
///     keychain.save(client.exportState())
public final class MAULClient: Sendable {
    private let core: Client

    /// A client with a new identity, not yet paired.
    public init(displayName: String, kind: DeviceKind) {
        core = Client.create(displayName: displayName, kind: kind)
    }

    /// A client restored from ``exportState()``.
    public init(restoring state: Data) throws {
        core = try Client.restore(state: state)
    }

    /// Everything needed to restore this client. It holds private keys:
    /// keep it in the Keychain.
    public func exportState() -> Data {
        core.exportState()
    }

    /// The paired hub's name, if any.
    public var hubName: String? {
        core.hubName()
    }

    /// Pairs with the hub that showed `link`, waiting for its approval.
    public func pair(link: String) async throws {
        try await core.pair(link: link)
    }

    /// Asks the paired hub for a reply and streams it.
    public func respond(
        messages: [Message],
        options: RespondOptions = RespondOptions()
    ) -> AsyncThrowingStream<Delta, Error> {
        AsyncThrowingStream { continuation in
            let task = Task { [core] in
                do {
                    let reply = try await core.respond(
                        bodyJson: Self.body(messages, options),
                        maxOutputTokens: options.maxOutputTokens)
                    while let delta = try await reply.next() {
                        try Task.checkCancellation()
                        continuation.yield(
                            Delta(
                                content: delta.content,
                                reasoning: delta.reasoning,
                                toolCallsJSON: delta.toolCallsJson))
                    }
                    continuation.finish()
                } catch {
                    continuation.finish(throwing: error)
                }
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    static func body(_ messages: [Message], _ options: RespondOptions) throws -> String {
        var body: [String: Any] = [
            "messages": try JSONSerialization.jsonObject(with: JSONEncoder().encode(messages)),
            "max_tokens": options.maxOutputTokens,
        ]
        if let tools = options.toolsJSON {
            body["tools"] = try JSONSerialization.jsonObject(with: tools)
        }
        return String(decoding: try JSONSerialization.data(withJSONObject: body), as: UTF8.self)
    }
}
