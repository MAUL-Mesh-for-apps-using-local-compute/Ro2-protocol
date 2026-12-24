import Foundation
import Network

/// A hub heard on the local network.
///
/// The name and ID are only what the hub claims. Pairing (the QR code or
/// link) is still what proves who it is.
///
/// ```swift
/// for await hubs in NearbyHub.browse() { list = hubs }
/// ```
public struct NearbyHub: Sendable, Hashable, Identifiable {
    /// The hub's node ID.
    ///
    /// ```swift
    /// let key = hub.id
    /// ```
    public let id: String
    /// The name the hub gave itself.
    ///
    /// ```swift
    /// Text(hub.name)
    /// ```
    public let name: String

    /// Lists the hubs on this network, again each time the list changes.
    /// Listening stops when the loop ends or its task is cancelled.
    ///
    /// An iOS app must list `_maul._udp` under `NSBonjourServices` and explain
    /// itself in `NSLocalNetworkUsageDescription`. If the person refuses, the
    /// stream ends and pairing by QR code still works.
    ///
    /// ```swift
    /// for await hubs in NearbyHub.browse() { print(hubs.map(\.name)) }
    /// ```
    public static func browse() -> AsyncStream<[NearbyHub]> {
        AsyncStream { continuation in
            let browser = NWBrowser(
                for: .bonjourWithTXTRecord(type: "_maul._udp", domain: nil), using: .udp)
            browser.browseResultsChangedHandler = { results, _ in
                let hubs = results.compactMap { result -> NearbyHub? in
                    guard case .bonjour(let record) = result.metadata else { return nil }
                    return NearbyHub(txt: record.dictionary)
                }
                continuation.yield(Set(hubs).sorted { $0.id < $1.id })
            }
            browser.stateUpdateHandler = { state in
                switch state {
                // `.waiting` is how a refused permission shows.
                case .failed, .waiting, .cancelled: continuation.finish()
                default: break
                }
            }
            continuation.onTermination = { _ in browser.cancel() }
            browser.start(queue: DispatchQueue(label: "dev.maul.browse"))
        }
    }

    init?(txt: [String: String]) {
        guard let node = txt["node"], !node.isEmpty else { return nil }
        id = node
        name = txt["name"] ?? ""
    }
}
