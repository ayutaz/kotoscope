import Foundation
import KotoScopeAzooKey
import KotoScopeIMECore
import os

/// Process-wide objects shared by all input controllers (one client is active at a time).
final class AppEnvironment {
    static let shared = AppEnvironment()

    static let bundleIdentifier = Bundle.main.bundleIdentifier ?? "dev.kotoscope.inputmethod.KotoScope"
    static let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0.0.0"
    /// AzooKeyKanaKanjiConverter revision pinned in Package.swift (shown in the menu).
    static let azooKeyRevision = "6da8174"

    let log = Logger(subsystem: AppEnvironment.bundleIdentifier, category: "ime")
    let paths = IMEDataPaths.current()
    let guardian = InputContextGuard()
    let panel = CandidatePanel()
    /// nil when the kana-kanji engine could not start (then every key is passed through).
    let session: CompositionSession?
    /// Human-readable state of the engines, for the input menu.
    let engineStatus: String
    let kotoscopeStatus: String

    private init() {
        let engine: AzooKeyEngine?
        do {
            guard let resources = Bundle.main.resourceURL else {
                throw AzooKeyEngineError.dictionaryNotFound("Bundle.main.resourceURL is nil")
            }
            engine = try AzooKeyEngine(
                dictionaryDirectory: resources.appendingPathComponent(AzooKeyEngine.bundledDictionaryDirectoryName),
                memoryDirectory: paths.azooKeyMemory)
            engineStatus = "かな漢字変換: AzooKeyKanaKanjiConverter (\(Self.azooKeyRevision))"
        } catch {
            log.fault("AzooKey engine unavailable: \(String(describing: error), privacy: .public)")
            engine = nil
            engineStatus = "かな漢字変換: 起動失敗（\(error)）"
        }

        var provider: (any KotoScopeCandidateProvider)?
        #if KOTOSCOPE_FFI
        do {
            let ffi = try FFICandidateProvider(dataDirectory: paths.engineDataDirectory,
                                               clientName: "kotoscope-macos/\(Self.version)")
            provider = ffi
            kotoscopeStatus = "KotoScope 辞書: 接続済み（\(ffi.serverName) / \(FFITransport.libraryVersion)）"
        } catch {
            log.error("KotoScope engine unavailable: \(String(describing: error), privacy: .public)")
            provider = nil
            kotoscopeStatus = "KotoScope 辞書: 接続失敗（\(error)）"
        }
        #else
        provider = nil
        kotoscopeStatus = "KotoScope 辞書: なし（Rust エンジンを含まないビルド）"
        #endif

        if let engine {
            let session = CompositionSession(engine: engine, provider: provider, configuration: Self.loadConfiguration())
            let log = self.log
            session.onProviderError = { error in
                log.error("KotoScope provider error: \(String(describing: error), privacy: .public)")
            }
            self.session = session
        } else {
            session = nil
        }
    }

    /// User settings (`defaults write dev.kotoscope.inputmethod.KotoScope <key> -bool YES|NO`).
    static func loadConfiguration() -> SessionConfiguration {
        var config = SessionConfiguration()
        let defaults = UserDefaults.standard
        if defaults.object(forKey: "liveConversion") != nil {
            config.liveConversion = defaults.bool(forKey: "liveConversion")
        }
        if defaults.object(forKey: "fullWidthSpace") != nil {
            config.fullWidthSpace = defaults.bool(forKey: "fullWidthSpace")
        }
        return config
    }
}
