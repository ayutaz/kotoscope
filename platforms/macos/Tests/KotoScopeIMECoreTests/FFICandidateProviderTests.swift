// Compiled only when built with KOTOSCOPE_FFI_LIB (the C ABI library is linked).
// Exercises the real C ABI: ks_engine_new → hello handshake → set_context → lookup → ks_engine_free.
#if KOTOSCOPE_FFI
import Foundation
import Testing
@testable import KotoScopeIMECore

@Suite("FFICandidateProvider (linked libkotoscope_ffi)")
struct FFICandidateProviderTests {
    @Test func handshakeContextAndLookupThroughTheCABI() throws {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("kotoscope-ffi-tests-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }

        let provider = try FFICandidateProvider(dataDirectory: dir, clientName: "kotoscope-macos-tests")
        #expect(!provider.serverName.isEmpty)
        #expect(!FFITransport.libraryVersion.isEmpty)
        try provider.setContext(app: "com.apple.TextEdit", sensitivity: .normal)
        let candidates = try provider.lookup(reading: "てすと", prefix: false, limit: 5)
        #expect(candidates.count <= 5)
        try provider.commit(reading: "てすと", surface: "テスト")
    }

    @Test func transportRejectsMalformedRequestsWithAnErrorResponse() throws {
        let transport = try FFITransport(dataDirectory: nil)
        let response = try WireCodec.decodeResponse(try transport.call("{not json"))
        guard case .error = response else {
            Issue.record("expected an error response, got \(response)")
            return
        }
    }
}
#endif
