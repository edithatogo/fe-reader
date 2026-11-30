// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "FeReaderMacOS",
    platforms: [
        .macOS(.v14),
        .iOS(.v17)
    ],
    products: [
        .library(name: "FeReaderShared", targets: ["FeReaderShared"]),
        .executable(name: "FeReaderXPCWorker", targets: ["FeReaderXPCWorker"]),
        .library(name: "FeReaderThumbnailExtension", targets: ["FeReaderThumbnailExtension"]),
        .library(name: "FeReaderWidgetExtension", targets: ["FeReaderWidgetExtension"]),
    ],
    targets: [
        .target(
            name: "FeReaderShared",
            path: "Sources/FeReaderShared"
        ),
        .executableTarget(
            name: "FeReaderXPCWorker",
            dependencies: ["FeReaderShared"],
            path: "Sources/FeReaderXPCWorker"
        ),
        .target(
            name: "FeReaderThumbnailExtension",
            dependencies: ["FeReaderShared"],
            path: "Sources/FeReaderThumbnailExtension"
        ),
        .target(
            name: "FeReaderWidgetExtension",
            dependencies: ["FeReaderShared"],
            path: "Sources/FeReaderWidgetExtension"
        ),
        .testTarget(
            name: "FeReaderSharedTests",
            dependencies: ["FeReaderShared"],
            path: "Tests/FeReaderSharedTests"
        ),
    ]
)
