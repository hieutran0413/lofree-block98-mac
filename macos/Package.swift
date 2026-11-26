// swift-tools-version: 6.0
import Foundation
import PackageDescription

let packageDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent().path
let rustLibPath = "\(packageDir)/../rust/target/release/libblock98_ffi.a"

let package = Package(
    name: "Block98Studio",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .executable(name: "Block98Studio", targets: ["Block98Studio"])
    ],
    targets: [
        .target(
            name: "CBlock98FFI",
            path: "Sources/CBlock98FFI",
            publicHeadersPath: "include"
        ),
        .executableTarget(
            name: "Block98Studio",
            dependencies: ["CBlock98FFI"],
            path: "Sources/Block98Studio",
            linkerSettings: [
                .unsafeFlags([rustLibPath]),
                .linkedFramework("IOKit"),
                .linkedFramework("CoreFoundation"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("ApplicationServices"),
                .linkedFramework("CoreBluetooth"),
                .linkedFramework("AppKit")
            ]
        ),
        .testTarget(
            name: "Block98StudioTests",
            dependencies: ["Block98Studio"],
            path: "Tests/Block98StudioTests",
            linkerSettings: [
                .unsafeFlags([rustLibPath]),
                .linkedFramework("IOKit"),
                .linkedFramework("CoreFoundation"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("ApplicationServices"),
                .linkedFramework("CoreBluetooth")
            ]
        )
    ]
)
