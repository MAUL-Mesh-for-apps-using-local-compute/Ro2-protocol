import Testing

@testable import MAULClient

@Test func readsAHubFromItsTextRecord() {
    let hub = NearbyHub(txt: ["node": "abc", "name": "Office", "v": "1"])
    #expect(hub?.id == "abc")
    #expect(hub?.name == "Office")
    #expect(NearbyHub(txt: ["name": "no node"]) == nil)
}
