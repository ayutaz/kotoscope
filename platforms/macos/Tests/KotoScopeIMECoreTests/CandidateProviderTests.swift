import Foundation
import Testing
@testable import KotoScopeIMECore

/// `ProtocolCandidateProvider` の JSON 変換とエラー処理を、記録用のトランスポートで確かめる。
/// トランスポートは「受け取ったリクエストを記録し、テストが指定した応答 JSON を返す」だけで、
/// Rust エンジンの代わりに候補を作ることはしない（エンジン本体の検証は Rust 側と結合後に行う）。
final class RecordingTransport: EngineTransport {
    var requests: [String] = []
    var responses: [Result<String, any Error>] = []

    func call(_ requestJSON: String) throws -> String {
        requests.append(requestJSON)
        guard !responses.isEmpty else { throw EngineTransportError.nullResponse }
        return try responses.removeFirst().get()
    }

    func requestTypes() throws -> [String] {
        try requests.map { json in
            let obj = try JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any]
            return obj?["type"] as? String ?? "?"
        }
    }
}

@Suite("ProtocolCandidateProvider")
struct CandidateProviderTests {
    private func makeProvider(_ transport: RecordingTransport) throws -> ProtocolCandidateProvider<RecordingTransport> {
        transport.responses.append(.success(#"{"type":"hello","server":"kotoscope/0.1.0","protocol_version":1}"#))
        return try ProtocolCandidateProvider(transport: transport, clientName: "test")
    }

    @Test func handshakeIsSentFirst() throws {
        let t = RecordingTransport()
        _ = try makeProvider(t)
        #expect(try t.requestTypes() == ["hello"])
    }

    @Test func rejectsProtocolVersionMismatch() {
        let t = RecordingTransport()
        t.responses.append(.success(#"{"type":"hello","server":"x","protocol_version":2}"#))
        #expect(throws: CandidateProviderError.protocolVersionMismatch(expected: 1, actual: 2)) {
            _ = try ProtocolCandidateProvider(transport: t, clientName: "test")
        }
    }

    @Test func lookupMapsCandidatesAndLayers() throws {
        let t = RecordingTransport()
        let p = try makeProvider(t)
        t.responses.append(.success(#"""
        {"type":"candidates","candidates":[
          {"surface":"Kubernetes","reading":"くばねてす","source":"project:kotoscope","score":9},
          {"surface":"クバネテス","reading":"くばねてす","source":"global","score":1}
        ]}
        """#))
        let result = try p.lookup(reading: "くばねてす", prefix: false, limit: 7)
        #expect(result.map(\.surface) == ["Kubernetes", "クバネテス"])
        #expect(result.map(\.layer) == [.project("kotoscope"), .global])
        let sent = try JSONSerialization.jsonObject(with: Data(t.requests[1].utf8)) as? NSDictionary
        #expect(sent == ["type": "lookup", "reading": "くばねてす", "mode": "exact", "limit": 7] as NSDictionary)
    }

    @Test func engineErrorIsSurfacedNotSwallowed() throws {
        let t = RecordingTransport()
        let p = try makeProvider(t)
        t.responses.append(.success(#"{"type":"error","code":"storage","message":"db locked"}"#))
        #expect(throws: CandidateProviderError.engine(code: .storage, message: "db locked")) {
            _ = try p.lookup(reading: "あ", prefix: true, limit: 1)
        }
    }

    @Test func unexpectedResponseTypeIsAnError() throws {
        let t = RecordingTransport()
        let p = try makeProvider(t)
        t.responses.append(.success(#"{"type":"ok"}"#))
        #expect(throws: CandidateProviderError.unexpectedResponse("ok")) {
            _ = try p.lookup(reading: "あ", prefix: false, limit: 1)
        }
    }

    @Test func transportFailurePropagates() throws {
        let t = RecordingTransport()
        let p = try makeProvider(t)
        t.responses.append(.failure(EngineTransportError.nullResponse))
        #expect(throws: EngineTransportError.nullResponse) {
            try p.setContext(app: "com.apple.TextEdit", sensitivity: .normal)
        }
    }

    @Test func commitIsNotSentUnlessContextAllowsLearning() throws {
        let t = RecordingTransport()
        let p = try makeProvider(t)
        // 既定（setContext 前）は unknown 扱い → 学習しない
        try p.commit(reading: "らぐ", surface: "RAG")
        #expect(try t.requestTypes() == ["hello"])

        t.responses.append(.success(#"{"type":"ok"}"#))
        try p.setContext(app: "com.apple.Safari", sensitivity: .sensitive)
        try p.commit(reading: "らぐ", surface: "RAG")
        #expect(try t.requestTypes() == ["hello", "set_context"])

        t.responses.append(.success(#"{"type":"ok"}"#))
        try p.setContext(app: "com.apple.TextEdit", sensitivity: .normal)
        t.responses.append(.success(#"{"type":"ok"}"#))
        try p.commit(reading: "らぐ", surface: "RAG")
        #expect(try t.requestTypes() == ["hello", "set_context", "set_context", "commit"])
    }

    @Test func setContextSendsBundleIdAndSensitivity() throws {
        let t = RecordingTransport()
        let p = try makeProvider(t)
        t.responses.append(.success(#"{"type":"ok"}"#))
        try p.setContext(app: "com.microsoft.VSCode", sensitivity: .normal)
        let sent = try JSONSerialization.jsonObject(with: Data(t.requests[1].utf8)) as? NSDictionary
        #expect(sent == ["type": "set_context", "app": "com.microsoft.VSCode", "sensitivity": "normal",
                         "path_hint": NSNull()] as NSDictionary)
    }
}

@Suite("CandidateLayer")
struct CandidateLayerTests {
    @Test func parsesRustLayerDisplayStrings() {
        #expect(CandidateLayer(source: "project:kotoscope") == .project("kotoscope"))
        #expect(CandidateLayer(source: "user") == .user)
        #expect(CandidateLayer(source: "global") == .global)
        #expect(CandidateLayer(source: "role:engineer") == .role("engineer"))
        #expect(CandidateLayer(source: "document:spec") == .document("spec"))
        #expect(CandidateLayer(source: "temporary") == .temporary)
        #expect(CandidateLayer(source: "app:com.apple.Terminal") == .app("com.apple.Terminal"))
        #expect(CandidateLayer(source: "team:core") == .team("core"))
        #expect(CandidateLayer(source: "engine") == .engine)
        #expect(CandidateLayer(source: "something") == .other("something"))
        // スコープ必須の層でスコープが無いものは不明扱い
        #expect(CandidateLayer(source: "project") == .other("project"))
        #expect(CandidateLayer(source: "project:") == .other("project:"))
    }

    @Test func tiers() {
        #expect(CandidateLayer.user.tier == .learned)
        #expect(CandidateLayer.project("a").tier == .contextual)
        #expect(CandidateLayer.document("a").tier == .contextual)
        #expect(CandidateLayer.temporary.tier == .contextual)
        #expect(CandidateLayer.global.tier == .supplementary)
        #expect(CandidateLayer.role("engineer").tier == .supplementary)
        #expect(CandidateLayer.other("x").tier == .supplementary)
    }
}
