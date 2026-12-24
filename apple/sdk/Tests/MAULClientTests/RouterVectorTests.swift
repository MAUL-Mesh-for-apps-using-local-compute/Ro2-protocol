import Foundation
import MAULCore
import Testing

@Test func routerAgreesWithTheSharedVectors() throws {
    var root = URL(fileURLWithPath: #filePath)
    // .../apple/sdk/Tests/MAULClientTests/<this file>
    for _ in 0..<5 { root.deleteLastPathComponent() }
    let file = root.appendingPathComponent("spec/test-vectors/router/vectors.json")
    let cases = try #require(
        JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [[String: Any]])
    #expect(cases.count >= 40)
    for one in cases {
        let scenario = try JSONSerialization.data(withJSONObject: one)
        let order = try routeScenario(scenarioJson: String(decoding: scenario, as: UTF8.self))
        #expect(order == one["expect"] as? [String], "\(one["name"] ?? "")")
    }
}
