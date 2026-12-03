import Foundation
import Testing
import KotoScopeIMECore
@testable import KotoScopeAzooKey

/// AzooKeyKanaKanjiConverter（固定コミット）と既定辞書を使った結合テスト。
/// アプリと同じく、辞書ディレクトリを明示して変換器を作る。
@Suite("AzooKeyEngine", .serialized)
struct AzooKeyEngineTests {
    /// SwiftPM が取得した AzooKey のチェックアウト内の既定辞書。
    static let dictionaryURL: URL = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent(".build/checkouts/AzooKeyKanaKanjiConverter/Sources/KanaKanjiConverterModuleWithDefaultDictionary/azooKey_dictionary_storage/Dictionary")

    static func memoryDirectory() throws -> URL {
        let url = FileManager.default.temporaryDirectory
            .appendingPathComponent("kotoscope-azookey-tests-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }

    static func makeEngine(memory: URL? = nil) throws -> AzooKeyEngine {
        #expect(FileManager.default.fileExists(atPath: dictionaryURL.appendingPathComponent("louds").path),
                "AzooKey dictionary not found at \(dictionaryURL.path); run `swift package resolve`")
        return try AzooKeyEngine(dictionaryDirectory: dictionaryURL, memoryDirectory: memory ?? memoryDirectory())
    }

    @Test func missingDictionaryIsAnError() throws {
        #expect(throws: AzooKeyEngineError.self) {
            _ = try AzooKeyEngine(dictionaryDirectory: URL(fileURLWithPath: "/nonexistent/Dictionary"),
                                  memoryDirectory: try Self.memoryDirectory())
        }
    }

    @Test func romajiBecomesKanaAndRawInputIsKept() throws {
        let e = try Self.makeEngine()
        e.insert("kanji")
        #expect(e.reading == "かんじ")
        #expect(e.cursor == 3)
        #expect(e.rawInput == "kanji")
        e.deleteBackward()
        #expect(e.reading == "かん")
        e.clear()
        #expect(e.reading.isEmpty)
    }

    @Test func wholeCandidatesConvertTheWholeReading() throws {
        let e = try Self.makeEngine()
        e.insert("kanji")
        let whole = e.wholeCandidates()
        #expect(whole.contains { $0.text == "漢字" })
        #expect(whole.allSatisfy { $0.readingCount == 3 })
    }

    @Test func candidatesIncludeFirstClauseForSentences() throws {
        let e = try Self.makeEngine()
        e.insert("kyouhaiitenkidesu")
        #expect(e.reading == "きょうはいいてんきです")
        let list = e.candidates(targetCount: nil)
        #expect(!list.isEmpty)
        #expect(list.allSatisfy { (1...e.reading.count).contains($0.readingCount) })
        #expect(list.contains { $0.readingCount < e.reading.count })
        #expect(Set(list.map { "\($0.text)/\($0.readingCount)" }).count == list.count)  // 重複なし
    }

    @Test func targetCountRestrictsConversionToPrefix() throws {
        let e = try Self.makeEngine()
        e.insert("kanjinosettei")
        let list = e.candidates(targetCount: 3)
        #expect(list.contains { $0.text == "漢字" })
        // 先頭は指定範囲全体の候補。後ろに範囲内のより短い候補（「感」「か」など）が続く（azooKey と同じ）。
        #expect(list.first?.readingCount == 3)
        #expect(list.allSatisfy { (1...3).contains($0.readingCount) })
        #expect(e.reading == "かんじのせってい")  // 変換範囲の指定で入力は変わらない
    }

    @Test func completingACandidateLeavesTheRemainder() throws {
        let e = try Self.makeEngine()
        e.insert("kanjinosettei")
        let kanji = try #require(e.candidates(targetCount: 3).first { $0.text == "漢字" })
        e.complete(kanji, learn: false)
        #expect(e.reading == "のせってい")
        #expect(e.cursor == 5)
        e.completeReading(count: 1)
        #expect(e.reading == "せってい")
        #expect(e.wholeCandidates().contains { $0.text == "設定" })
    }

    @Test func learningIsWrittenOnlyWhenAllowed() throws {
        let fm = FileManager.default
        let noLearn = try Self.memoryDirectory()
        do {
            let e = try Self.makeEngine(memory: noLearn)
            e.insert("kanji")
            let c = try #require(e.wholeCandidates().first { $0.text == "幹事" })
            e.complete(c, learn: false)
            e.flushLearning()
        }
        #expect(try fm.contentsOfDirectory(atPath: noLearn.path).isEmpty)

        let learn = try Self.memoryDirectory()
        let e = try Self.makeEngine(memory: learn)
        e.insert("kanji")
        let c = try #require(e.wholeCandidates().first { $0.text == "幹事" })
        e.complete(c, learn: true)
        e.flushLearning()
        #expect(try !fm.contentsOfDirectory(atPath: learn.path).isEmpty)
    }

    @Test func sessionConvertsWithAzooKey() throws {
        let e = try Self.makeEngine()
        var config = SessionConfiguration()
        config.liveConversion = true
        let s = CompositionSession(engine: e, provider: nil, configuration: config)
        for ch in "kanji" { _ = s.handle(.character(String(ch))) }
        let out = s.handle(.space)
        #expect(out.candidates?.items.contains { $0.text == "漢字" } == true)
        let index = try #require(out.candidates?.items.firstIndex { $0.text == "漢字" })
        let commit = s.selectCandidate(at: index)
        #expect(commit.commitText == "漢字")
        #expect(s.phase == .idle)
    }

    @Test func functionKeysUseAzooKeyRawInput() throws {
        let e = try Self.makeEngine()
        let s = CompositionSession(engine: e, provider: nil)
        for ch in "tesuto" { _ = s.handle(.character(String(ch))) }
        #expect(s.handle(.function(7)).commitText == "テスト")
        for ch in "tesuto" { _ = s.handle(.character(String(ch))) }
        #expect(s.handle(.function(10)).commitText == "tesuto")
    }
}
