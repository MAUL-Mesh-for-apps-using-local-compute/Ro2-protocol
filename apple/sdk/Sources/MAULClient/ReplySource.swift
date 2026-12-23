/// Anything that can stream a reply: a paired hub, a test double, or your
/// own provider.
///
///     func ask(_ source: some ReplySource) -> AsyncThrowingStream<Delta, Error> {
///         source.respond(messages: [Message(role: .user, content: "Hi")], options: .init())
///     }
public protocol ReplySource: Sendable {
    /// Streams the reply to `messages`.
    func respond(messages: [Message], options: RespondOptions) -> AsyncThrowingStream<Delta, Error>
}

extension MAULClient: ReplySource {}

/// Why ``FallbackSource`` gave up.
///
///     catch FallbackError.exhausted(let last) { print(last as Any) }
public enum FallbackError: Error {
    /// No source gave a first delta. Carries the last failure.
    case exhausted((any Error)?)
    /// A source produced nothing within the time allowed.
    case firstDeltaTimeout
}

/// Tries each source in order until one starts replying, with the same rules
/// as the Rust client: move on after an error or no first delta in time,
/// except `unauthorized`, which is thrown at once. Once a reply has started,
/// a failure is thrown, since part of the answer is already shown.
///
///     let source = FallbackSource([homeHub, officeHub])
public struct FallbackSource: ReplySource {
    private let sources: [any ReplySource]
    private let firstDeltaTimeout: Duration

    /// Creates a source that prefers earlier entries of `sources`.
    public init(_ sources: [any ReplySource], firstDeltaTimeout: Duration = .seconds(30)) {
        self.sources = sources
        self.firstDeltaTimeout = firstDeltaTimeout
    }

    public func respond(
        messages: [Message],
        options: RespondOptions
    ) -> AsyncThrowingStream<Delta, Error> {
        AsyncThrowingStream { continuation in
            let task = Task {
                var last: (any Error)?
                for source in sources {
                    var started = false
                    do {
                        let reply = Self.expiring(
                            source.respond(messages: messages, options: options),
                            after: firstDeltaTimeout)
                        for try await delta in reply {
                            started = true
                            continuation.yield(delta)
                        }
                        continuation.finish()
                        return
                    } catch {
                        if started || Task.isCancelled || Self.isUnauthorized(error) {
                            continuation.finish(throwing: error)
                            return
                        }
                        last = error
                    }
                }
                continuation.finish(throwing: FallbackError.exhausted(last))
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    private static func isUnauthorized(_ error: any Error) -> Bool {
        if case MAULError.Refused(let code, _) = error { return code == "unauthorized" }
        return false
    }

    /// Fails `stream` if its first delta does not arrive in time.
    private static func expiring(
        _ stream: AsyncThrowingStream<Delta, Error>,
        after timeout: Duration
    ) -> AsyncThrowingStream<Delta, Error> {
        AsyncThrowingStream { continuation in
            let gate = Gate()
            let pump = Task {
                do {
                    for try await delta in stream {
                        guard await gate.start() else { return }
                        continuation.yield(delta)
                    }
                    if await gate.start() { continuation.finish() }
                } catch {
                    if await gate.start() { continuation.finish(throwing: error) }
                }
            }
            let watchdog = Task {
                try await Task.sleep(for: timeout)
                if await gate.expire() {
                    continuation.finish(throwing: FallbackError.firstDeltaTimeout)
                    pump.cancel()
                }
            }
            continuation.onTermination = { _ in
                pump.cancel()
                watchdog.cancel()
            }
        }
    }
}

/// Decides whether the reply or its deadline came first.
private actor Gate {
    private var started = false
    private var expired = false

    func start() -> Bool {
        if !expired { started = true }
        return started
    }

    func expire() -> Bool {
        if !started { expired = true }
        return expired
    }
}
