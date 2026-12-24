// swift-tools-version: 6.0
import PackageDescription

// Run `scripts/build-xcframework.sh` first. `swift run` opens the sample on a
// Mac.
let package = Package(
    name: "MaulSample",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [.library(name: "MaulSample", targets: ["MaulSample"])],
    dependencies: [.package(path: "../sdk")],
    targets: [
        .target(
            name: "MaulSample",
            dependencies: [.product(name: "MAULClient", package: "sdk")]),
        // A window around the view, so `swift run` works on a Mac.
        .executableTarget(name: "MaulSampleMac", dependencies: ["MaulSample"]),
    ]
)
