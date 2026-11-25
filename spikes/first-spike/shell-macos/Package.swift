// swift-tools-version:6.0
// Minimal macOS notch shell for the first spike. Links the Rust host static
// library; run.sh passes its search path with -Xlinker.
import PackageDescription

let package = Package(
    name: "PandoreSpikeShell",
    defaultLocalization: "en",
    platforms: [.macOS(.v14)],
    targets: [
        .systemLibrary(name: "CPandoreHost", path: "Sources/CPandoreHost"),
        .executableTarget(
            name: "PandoreSpikeShell",
            dependencies: ["CPandoreHost"],
            resources: [.process("Resources")]
        ),
    ]
)
