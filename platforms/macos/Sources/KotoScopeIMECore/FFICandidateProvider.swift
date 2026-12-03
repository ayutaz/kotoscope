// Compiled only when the package is built with KOTOSCOPE_FFI_LIB=/abs/path/libkotoscope_ffi.a
// (see Package.swift). Without it the IME runs on AzooKey candidates only.
#if KOTOSCOPE_FFI
import CKotoScope
import Foundation

/// `EngineTransport` over the C ABI of `crates/kotoscope-ffi`.
///
/// Not thread-safe: the IME calls it from the main thread only.
public final class FFITransport: EngineTransport {
    private let engine: OpaquePointer

    /// - Parameter dataDirectory: KotoScope data directory; nil → engine default.
    public init(dataDirectory: URL?) throws {
        let handle: OpaquePointer? = if let dataDirectory {
            dataDirectory.withUnsafeFileSystemRepresentation { ks_engine_new($0) }
        } else {
            ks_engine_new(nil)
        }
        guard let handle else {
            throw EngineTransportError.engineUnavailable(dataDirectory?.path ?? "(default)")
        }
        engine = handle
    }

    deinit {
        ks_engine_free(engine)
    }

    public func call(_ requestJSON: String) throws -> String {
        guard let raw = requestJSON.withCString({ ks_engine_call(engine, $0) }) else {
            throw EngineTransportError.nullResponse
        }
        defer { ks_string_free(raw) }
        guard let response = String(validatingCString: raw) else { throw EngineTransportError.invalidUTF8 }
        return response
    }

    /// `ks_version()` of the linked Rust library.
    public static var libraryVersion: String {
        guard let v = ks_version() else { return "unknown" }
        return String(cString: v)
    }
}

/// KotoScope candidates from the Rust engine linked through the C ABI.
public final class FFICandidateProvider: KotoScopeCandidateProvider {
    private let inner: ProtocolCandidateProvider<FFITransport>

    public init(dataDirectory: URL?, clientName: String) throws {
        inner = try ProtocolCandidateProvider(transport: try FFITransport(dataDirectory: dataDirectory),
                                              clientName: clientName)
    }

    public var serverName: String { inner.serverName }

    public func setContext(app: String?, sensitivity: InputSensitivity) throws {
        try inner.setContext(app: app, sensitivity: sensitivity)
    }

    public func lookup(reading: String, prefix: Bool, limit: Int) throws -> [KotoScopeCandidate] {
        try inner.lookup(reading: reading, prefix: prefix, limit: limit)
    }

    public func commit(reading: String, surface: String) throws {
        try inner.commit(reading: reading, surface: surface)
    }
}
#endif
