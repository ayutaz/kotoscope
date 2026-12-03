import Foundation
import Testing
@testable import KotoScopeIMECore

/// JSON の形は `crates/kotoscope-protocol/src/lib.rs`（serde）と一致させる。
/// 期待値の JSON は Rust 側のテストと同じ文字列を使い、キー順に依存しないよう辞書として比較する。
@Suite("WireProtocol")
struct WireProtocolTests {
    private func object(_ json: String) throws -> NSDictionary {
        let data = try #require(json.data(using: .utf8))
        return try #require(try JSONSerialization.jsonObject(with: data) as? NSDictionary)
    }

    @Test func lookupRequestMatchesRustShape() throws {
        let json = try WireCodec.encode(.lookup(reading: "くばねてす", mode: .prefix, limit: 5))
        #expect(try object(json) == object(#"{"type":"lookup","reading":"くばねてす","mode":"prefix","limit":5}"#))
    }

    @Test func helloRequestMatchesRustShape() throws {
        let json = try WireCodec.encode(.hello(client: "kotoscope-macos/0.1.0", protocolVersion: 1))
        #expect(try object(json) == object(#"{"type":"hello","client":"kotoscope-macos/0.1.0","protocol_version":1}"#))
    }

    @Test func setContextEncodesNullsLikeSerde() throws {
        let json = try WireCodec.encode(.setContext(app: nil, sensitivity: .unknown, pathHint: nil))
        #expect(try object(json) == object(#"{"type":"set_context","app":null,"sensitivity":"unknown","path_hint":null}"#))
        let json2 = try WireCodec.encode(
            .setContext(app: "com.microsoft.VSCode", sensitivity: .normal, pathHint: "/Users/me/src/kotoscope"))
        #expect(try object(json2) == object(
            #"{"type":"set_context","app":"com.microsoft.VSCode","sensitivity":"normal","path_hint":"/Users/me/src/kotoscope"}"#))
    }

    @Test func unitRequestsMatchRustShape() throws {
        #expect(try object(WireCodec.encode(.reset)) == object(#"{"type":"reset"}"#))
        #expect(try object(WireCodec.encode(.reload)) == object(#"{"type":"reload"}"#))
        #expect(try object(WireCodec.encode(.status)) == object(#"{"type":"status"}"#))
        #expect(try object(WireCodec.encode(.commit(reading: "らぐ", surface: "RAG")))
            == object(#"{"type":"commit","reading":"らぐ","surface":"RAG"}"#))
    }

    @Test func decodesCandidatesWithOptionalAnnotation() throws {
        let json = #"""
        {"type":"candidates","candidates":[
          {"surface":"Kubernetes","reading":"くばねてす","annotation":"project","source":"project:kotoscope","score":12.5},
          {"surface":"RAG","reading":"らぐ","source":"user","score":3}
        ]}
        """#
        let response = try WireCodec.decodeResponse(json)
        #expect(response == .candidates([
            CandidateDTO(surface: "Kubernetes", reading: "くばねてす", annotation: "project",
                         source: "project:kotoscope", score: 12.5),
            CandidateDTO(surface: "RAG", reading: "らぐ", annotation: nil, source: "user", score: 3),
        ]))
    }

    @Test func decodesHelloOkStatusAndError() throws {
        #expect(try WireCodec.decodeResponse(#"{"type":"ok"}"#) == .ok)
        #expect(try WireCodec.decodeResponse(#"{"type":"hello","server":"kotoscope/0.1.0","protocol_version":1}"#)
            == .hello(server: "kotoscope/0.1.0", protocolVersion: 1))
        #expect(try WireCodec.decodeResponse(
            #"{"type":"status","project":null,"layers":["global","user"],"entries":42,"index_version":7,"learning_allowed":false}"#)
            == .status(EngineStatus(project: nil, layers: ["global", "user"], entries: 42, indexVersion: 7,
                                    learningAllowed: false)))
        #expect(try WireCodec.decodeResponse(#"{"type":"error","code":"invalid_input","message":"bad"}"#)
            == .error(code: .invalidInput, message: "bad"))
    }

    @Test func unknownErrorCodeIsPreservedNotDropped() throws {
        // Rust 側で ErrorCode が追加されても（append only）デコードに失敗しない。
        let r = try WireCodec.decodeResponse(#"{"type":"error","code":"quota","message":"x"}"#)
        #expect(r == .error(code: EngineErrorCode(rawValue: "quota"), message: "x"))
    }

    @Test func compositionResponseIsRecognizedButUnsupported() throws {
        let r = try WireCodec.decodeResponse(#"{"type":"composition","state":{"consumed":true,"segments":[],"cursor":0,"mode":"hiragana"}}"#)
        #expect(r == .composition)
    }

    @Test func malformedAndUnknownTypesThrow() {
        #expect(throws: WireError.self) { try WireCodec.decodeResponse("not json") }
        #expect(throws: WireError.self) { try WireCodec.decodeResponse(#"{"type":"bogus"}"#) }
        #expect(throws: WireError.self) { try WireCodec.decodeResponse(#"{"type":"candidates"}"#) }
    }

    @Test func oversizedResponseIsRejected() {
        let big = String(repeating: " ", count: WireProtocol.maxMessageBytes + 1)
        #expect(throws: WireError.tooLarge(WireProtocol.maxMessageBytes + 1)) {
            try WireCodec.decodeResponse(big)
        }
    }

    @Test func sensitivityGatesLearning() {
        #expect(InputSensitivity.normal.allowsLearning)
        #expect(!InputSensitivity.sensitive.allowsLearning)
        #expect(!InputSensitivity.unknown.allowsLearning)
        #expect(!InputSensitivity.unknown.allowsContextCapture)
    }
}
