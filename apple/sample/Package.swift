// swift-tools-version: 6.0
import PackageDescription

// Run `scripts/build-xcframework.sh` first. `swift run` opens the sample on a
// Mac.
let package = Package(
    name: "MaulSample",
    platforms: [.iOS(.v17), .macOS(.v14)],
    dependencies: [.package(path: "../sdk")],
    targets: [
        .executableTarget(
            name: "MaulSample",
            dependencies: [.product(name: "MAULClient", package: "sdk")])
    ]
)
