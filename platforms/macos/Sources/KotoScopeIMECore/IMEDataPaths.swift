import Foundation

/// Where the IME keeps its files. Same root as the Rust CLI (`crates/kotoscope-cli/src/paths.rs`):
/// `KOTOSCOPE_HOME` if set, else the OS data directory of `ProjectDirs("dev", "KotoScope", "KotoScope")`,
/// so that `kotoscope purge` removes the IME's learning data too.
public struct IMEDataPaths: Equatable, Sendable {
    public var root: URL
    /// Directory passed to `ks_engine_new` (nil → the engine's own default, which is the same root).
    public var engineDataDirectory: URL?

    /// AzooKey's learning memory.
    public var azooKeyMemory: URL {
        root.appendingPathComponent("macos-ime", isDirectory: true)
            .appendingPathComponent("azookey-memory", isDirectory: true)
    }

    public static func resolve(environment: [String: String], applicationSupport: URL) -> IMEDataPaths {
        if let home = environment["KOTOSCOPE_HOME"], !home.isEmpty {
            let url = URL(fileURLWithPath: home, isDirectory: true)
            return IMEDataPaths(root: url, engineDataDirectory: url)
        }
        return IMEDataPaths(
            root: applicationSupport.appendingPathComponent("dev.KotoScope.KotoScope", isDirectory: true),
            engineDataDirectory: nil)
    }

    public static func current() -> IMEDataPaths {
        let appSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support")
        return resolve(environment: ProcessInfo.processInfo.environment, applicationSupport: appSupport)
    }
}
