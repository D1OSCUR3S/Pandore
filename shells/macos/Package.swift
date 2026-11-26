// swift-tools-version:6.0
// Pandore macOS shell. Built and bundled by build.sh, which builds the Rust
// core first and passes its library path with -Xlinker.
import PackageDescription

let package = Package(
    name: "PandoreShell",
    platforms: [.macOS(.v14)],
    targets: [
        // Logic without a window: message models, geometry, panel state,
        // host string lookup. Tested by PandoreShellTests.
        .target(name: "PandoreShellCore"),
        // The C ABI of crates/pandore-ffi.
        .systemLibrary(name: "CPandore", path: "Sources/CPandore"),
        .executableTarget(
            name: "PandoreShell",
            dependencies: ["PandoreShellCore", "CPandore"]
        ),
        .testTarget(
            name: "PandoreShellTests",
            dependencies: ["PandoreShellCore"],
            // Written by `cargo test -p pandore-ffi -- --ignored write_shell_fixtures`.
            resources: [.copy("Fixtures")]
        ),
    ]
)
