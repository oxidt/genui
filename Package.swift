// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "OxidtGenUI",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [.library(name: "OxidtGenUI", targets: ["OxidtGenUI"])],
    targets: [
        .target(name: "OxidtGenUI", path: "swift/Sources"),
        .testTarget(name: "GenUITests", dependencies: ["OxidtGenUI"], path: "swift/Tests")
    ]
)
