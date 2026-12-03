import Foundation
import Testing
@testable import KotoScopeIMECore

@Suite("IMEDataPaths")
struct DataPathsTests {
    let appSupport = URL(fileURLWithPath: "/Users/me/Library/Application Support", isDirectory: true)

    @Test func defaultMatchesRustDirectoriesCrate() {
        // Rust: directories::ProjectDirs::from("dev", "KotoScope", "KotoScope").data_dir()
        let p = IMEDataPaths.resolve(environment: [:], applicationSupport: appSupport)
        #expect(p.root.path == "/Users/me/Library/Application Support/dev.KotoScope.KotoScope")
        #expect(p.azooKeyMemory.path == "/Users/me/Library/Application Support/dev.KotoScope.KotoScope/macos-ime/azookey-memory")
        #expect(p.engineDataDirectory == nil)  // Rust 側の既定に任せる
    }

    @Test func kotoscopeHomeOverrides() {
        let p = IMEDataPaths.resolve(environment: ["KOTOSCOPE_HOME": "/tmp/ks"], applicationSupport: appSupport)
        #expect(p.root.path == "/tmp/ks")
        #expect(p.engineDataDirectory?.path == "/tmp/ks")
        #expect(p.azooKeyMemory.path == "/tmp/ks/macos-ime/azookey-memory")
    }

    @Test func emptyKotoscopeHomeIsIgnored() {
        let p = IMEDataPaths.resolve(environment: ["KOTOSCOPE_HOME": ""], applicationSupport: appSupport)
        #expect(p.root.lastPathComponent == "dev.KotoScope.KotoScope")
    }
}
