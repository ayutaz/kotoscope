// swift-tools-version: 6.1
//
// KotoScope macOS IME (InputMethodKit).
//
// Targets:
// - KotoScopeIMECore : IMK-independent logic (protocol JSON, candidate merging, input-context
//                      guard, key mapping, composition state machine). Fully unit-tested.
// - KotoScopeAzooKey : kana-kanji engine adapter on AzooKeyKanaKanjiConverter (pinned commit).
// - KotoScopeIME     : the InputMethodKit executable. `scripts/build-app.sh` wraps it in an .app.
//
// The Rust engine (`crates/kotoscope-ffi`, static library `libkotoscope_ffi.a`) is optional:
// set `KOTOSCOPE_FFI_LIB=/abs/path/libkotoscope_ffi.a` to compile `FFICandidateProvider` and link
// the library. Without it the IME runs on AzooKey candidates only.

import PackageDescription

/// AzooKeyKanaKanjiConverter is 0.x (breaking changes in minor versions), so we pin a commit.
/// Same revision as azooKey-Desktop 42173d3 (Core/Package.swift). Traits (Zenzai) stay disabled.
let azooKeyRevision = "6da817432df43103904332a237a424a1ff015d14"

let ffiLibrary: String? = {
    guard let value = Context.environment["KOTOSCOPE_FFI_LIB"], !value.isEmpty else { return nil }
    return value
}()

var coreDependencies: [Target.Dependency] = []
var coreSwiftSettings: [SwiftSetting] = []
var ffiLinkerSettings: [LinkerSetting] = []
var extraTargets: [Target] = []

if let ffiLibrary {
    extraTargets.append(.systemLibrary(name: "CKotoScope", path: "Sources/CKotoScope"))
    coreDependencies.append("CKotoScope")
    coreSwiftSettings.append(.define("KOTOSCOPE_FFI"))
    // Rust staticlibs on macOS commonly need these system frameworks/libraries
    // (see `cargo rustc -- --print native-static-libs`). Extra flags can be passed with
    // KOTOSCOPE_FFI_EXTRA_LDFLAGS (space separated).
    let extra = (Context.environment["KOTOSCOPE_FFI_EXTRA_LDFLAGS"] ?? "")
        .split(separator: " ").map(String.init)
    ffiLinkerSettings = [
        .unsafeFlags([ffiLibrary] + extra),
        .linkedFramework("CoreFoundation"),
        .linkedFramework("Security"),
        .linkedLibrary("iconv"),
    ]
}

let package = Package(
    name: "KotoScopeIME",
    platforms: [.macOS(.v13)],
    products: [
        .library(name: "KotoScopeIMECore", targets: ["KotoScopeIMECore"]),
        .library(name: "KotoScopeAzooKey", targets: ["KotoScopeAzooKey"]),
        .executable(name: "KotoScopeIME", targets: ["KotoScopeIME"]),
    ],
    dependencies: [
        .package(
            url: "https://github.com/azooKey/AzooKeyKanaKanjiConverter",
            revision: azooKeyRevision
        ),
    ],
    targets: extraTargets + [
        .target(
            name: "KotoScopeIMECore",
            dependencies: coreDependencies,
            swiftSettings: coreSwiftSettings,
            linkerSettings: ffiLinkerSettings
        ),
        .target(
            name: "KotoScopeAzooKey",
            dependencies: [
                "KotoScopeIMECore",
                .product(
                    name: "KanaKanjiConverterModuleWithDefaultDictionary",
                    package: "AzooKeyKanaKanjiConverter"
                ),
            ]
        ),
        .executableTarget(
            name: "KotoScopeIME",
            dependencies: ["KotoScopeIMECore", "KotoScopeAzooKey"],
            // InputMethodKit predates Swift concurrency annotations; IMK calls the controller on
            // the main thread. Swift 5 mode avoids Sendable noise around `Any!` client objects.
            swiftSettings: coreSwiftSettings + [.swiftLanguageMode(.v5)],
            linkerSettings: [
                .linkedFramework("InputMethodKit"),
                .linkedFramework("Carbon"),
            ]
        ),
        .testTarget(
            name: "KotoScopeIMECoreTests",
            dependencies: ["KotoScopeIMECore"],
            swiftSettings: coreSwiftSettings
        ),
        .testTarget(
            name: "KotoScopeAzooKeyTests",
            dependencies: ["KotoScopeAzooKey"]
        ),
    ]
)
