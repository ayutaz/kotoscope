import Foundation
@testable import KotoScopeIMECore

/// 状態機械のテスト用の小さなかな漢字エンジン。
/// ローマ字表と辞書表だけで動く決定的な実装で、`CompositionSession` の遷移を検証するために使う。
/// 本番のエンジン（AzooKey）は `KotoScopeAzooKeyTests` で実物を使って検証する。
final class TableEngine: KanaKanjiEngine {
    static let romaji: [String: String] = [
        "a": "あ", "i": "い", "u": "う", "e": "え", "o": "お",
        "ka": "か", "ku": "く", "ji": "じ", "no": "の", "na": "な", "ne": "ね",
        "se": "せ", "te": "て", "tte": "って", "su": "す", "ba": "ば", "ra": "ら", "gu": "ぐ",
        "nn": "ん", "-": "ー",
    ]

    var dictionary: [String: [String]]
    private var units: [(raw: String, kana: String)] = []
    private var pending = ""
    private var stored: [Int: EngineCandidate] = [:]
    private var nextID = 0
    private(set) var completed: [(text: String, learn: Bool)] = []
    private(set) var completedReadings: [Int] = []
    private(set) var flushCount = 0

    init(dictionary: [String: [String]]) {
        self.dictionary = dictionary
    }

    var reading: String { units.map(\.kana).joined() + pending }
    var cursor: Int { reading.count }
    var rawInput: String { units.map(\.raw).joined() + pending }

    func insert(_ text: String) {
        stored = [:]
        for ch in text {
            pending.append(ch)
            resolvePending(final: false)
        }
    }

    private func resolvePending(final: Bool) {
        while !pending.isEmpty {
            if let kana = Self.romaji[pending] {
                units.append((pending, kana))
                pending = ""
                return
            }
            if pending.count >= 2, pending.first == "n",
               let next = pending.dropFirst().first, !"aiueoyn".contains(next) {
                units.append(("n", "ん"))
                pending.removeFirst()
                continue
            }
            if Self.romaji.keys.contains(where: { $0.hasPrefix(pending) }) { return }
            if pending.unicodeScalars.allSatisfy({ !$0.isASCII }) {
                units.append((pending, pending))
                pending = ""
                return
            }
            let first = String(pending.removeFirst())
            units.append((first, first))
        }
    }

    func deleteBackward() {
        stored = [:]
        if !pending.isEmpty { pending.removeLast(); return }
        guard let last = units.popLast() else { return }
        if last.kana.count > 1 { units.append((last.raw, String(last.kana.dropLast()))) }
    }

    func moveCursor(by offset: Int) {}

    func clear() {
        stored = [:]
        units = []
        pending = ""
    }

    private func make(_ text: String, _ count: Int) -> EngineCandidate {
        defer { nextID += 1 }
        let c = EngineCandidate(text: text, readingCount: count, id: nextID)
        stored[c.id] = c
        return c
    }

    func candidates(targetCount: Int?) -> [EngineCandidate] {
        let r = reading
        let target = String(r.prefix(targetCount ?? r.count))
        if let words = dictionary[target] {
            return (words + (words.contains(target) ? [] : [target])).map { make($0, target.count) }
        }
        if targetCount == nil {
            for len in stride(from: target.count - 1, through: 1, by: -1) {
                let p = String(target.prefix(len))
                if let words = dictionary[p] {
                    return words.map { make($0, len) } + [make(target, target.count)]
                }
            }
        }
        return [make(target, target.count)]
    }

    func wholeCandidates() -> [EngineCandidate] {
        let r = reading
        return (dictionary[r] ?? [r]).map { make($0, r.count) }
    }

    func complete(_ candidate: EngineCandidate, learn: Bool) {
        precondition(stored[candidate.id] != nil, "stale candidate \(candidate)")
        completed.append((candidate.text, learn))
        completeReading(count: candidate.readingCount)
    }

    func completeReading(count: Int) {
        stored = [:]
        completedReadings.append(count)
        var remaining = count
        while remaining > 0, !units.isEmpty {
            let u = units.removeFirst()
            if u.kana.count <= remaining {
                remaining -= u.kana.count
            } else {
                units.insert((u.raw, String(u.kana.dropFirst(remaining))), at: 0)
                remaining = 0
            }
        }
        if remaining > 0 { pending = String(pending.dropFirst(remaining)) }
    }

    func flushLearning() { flushCount += 1 }
}

/// `KotoScopeCandidateProvider` のテスト用実装：読み → 候補の表を返し、呼び出しを記録する。
final class StubProvider: KotoScopeCandidateProvider {
    var table: [String: [KotoScopeCandidate]] = [:]
    var failure: (any Error)?
    private(set) var lookups: [String] = []
    private(set) var commits: [(reading: String, surface: String)] = []
    private(set) var contexts: [(app: String?, sensitivity: InputSensitivity)] = []

    func add(_ surface: String, _ reading: String, _ source: String) {
        table[reading, default: []].append(KotoScopeCandidate(
            dto: CandidateDTO(surface: surface, reading: reading, annotation: nil, source: source, score: 1)))
    }

    func setContext(app: String?, sensitivity: InputSensitivity) throws {
        contexts.append((app, sensitivity))
    }

    func lookup(reading: String, prefix: Bool, limit: Int) throws -> [KotoScopeCandidate] {
        lookups.append(reading)
        if let failure { throw failure }
        return Array((table[reading] ?? []).prefix(limit))
    }

    func commit(reading: String, surface: String) throws {
        commits.append((reading, surface))
    }
}

struct StubError: Error, Equatable {}
