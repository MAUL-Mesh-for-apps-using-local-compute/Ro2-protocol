// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "MAUL",
    platforms: [
        .iOS(.v17),
        .macOS(.v14),
    ],
    products: [
        .library(name: "MAUL", targets: ["MAUL"])
    ],
    targets: [
        .target(name: "MAUL"),
        .testTarget(name: "MAULTests", dependencies: ["MAUL"]),
    ]
)
