/// Merges kana-kanji engine (AzooKey) candidates with KotoScope dictionary candidates.
///
/// Rules (also documented in platforms/macos/README.md「候補統合の規則」):
/// 1. KotoScope candidates are kept only if their reading (normalised to hiragana) is a non-empty
///    prefix of the conversion target. Their `readingCount` is that prefix length.
/// 2. Duplicates are merged: same surface *and* same reading length → one row that keeps both
///    origins (the KotoScope layer is shown as the annotation). Among KotoScope duplicates the
///    strongest layer wins.
/// 3. KotoScope candidates are ordered by layer tier (user → contextual → supplementary), then by
///    longer reading match, then by the engine's (Rust) order.
/// 4. The engine's first candidate stays first, except:
///    a. a user-layer candidate (the user chose it for this reading before) that covers at least
///       as much of the reading as the engine's first candidate, or
///    b. a contextual candidate (project/document/app/team/session) that covers at least as much
///       of the reading, when the engine's first candidate is unconverted kana (no conversion).
/// 5. Other user/contextual candidates go right after the first row, at most `maxPromoted` in total.
/// 6. Supplementary candidates (global, role, unknown) and promotion overflow are inserted after the
///    engine's first `supplementaryOffset` candidates. If they duplicate an engine candidate, the
///    engine position is kept and only the annotation is added.
public struct CandidateMerger: Sendable {
    public var maxPromoted: Int
    public var supplementaryOffset: Int

    public init(maxPromoted: Int = 3, supplementaryOffset: Int = 5) {
        self.maxPromoted = max(0, maxPromoted)
        self.supplementaryOffset = max(0, supplementaryOffset)
    }

    private struct Ranked {
        var candidate: KotoScopeCandidate
        var readingCount: Int
        var order: Int
        var tier: CandidateLayer.Tier { candidate.layer.tier }
    }

    private struct Key: Hashable {
        var text: String
        var readingCount: Int
    }

    public func merge(engine: [EngineCandidate], kotoscope: [KotoScopeCandidate], targetReading: String)
        -> [MergedCandidate]
    {
        let target = KanaTransform.hiragana(targetReading)

        // Rule 1 + 2 (dedupe among KotoScope candidates, strongest tier wins).
        var bestByKey: [Key: Ranked] = [:]
        var keyOrder: [Key] = []
        for (order, k) in kotoscope.enumerated() {
            let reading = KanaTransform.hiragana(k.reading)
            guard !reading.isEmpty, target.hasPrefix(reading) else { continue }
            let ranked = Ranked(candidate: k, readingCount: reading.count, order: order)
            let key = Key(text: k.surface, readingCount: ranked.readingCount)
            if let existing = bestByKey[key] {
                if ranked.tier < existing.tier { bestByKey[key] = Ranked(candidate: k, readingCount: ranked.readingCount,
                                                                         order: existing.order) }
            } else {
                bestByKey[key] = ranked
                keyOrder.append(key)
            }
        }
        // Rule 3.
        let ranked = keyOrder.compactMap { bestByKey[$0] }.sorted {
            if $0.tier != $1.tier { return $0.tier < $1.tier }
            if $0.readingCount != $1.readingCount { return $0.readingCount > $1.readingCount }
            return $0.order < $1.order
        }
        let promotable = ranked.filter { $0.tier <= .contextual }
        var promoted = Array(promotable.prefix(maxPromoted))
        let supplementary = Array(promotable.dropFirst(maxPromoted)) + ranked.filter { $0.tier == .supplementary }

        var engineIndex: [Key: Int] = [:]
        for (i, e) in engine.enumerated() where engineIndex[Key(text: e.text, readingCount: e.readingCount)] == nil {
            engineIndex[Key(text: e.text, readingCount: e.readingCount)] = i
        }
        func key(_ r: Ranked) -> Key { Key(text: r.candidate.surface, readingCount: r.readingCount) }

        var placedEngine = Set<Int>()
        var result: [MergedCandidate] = []
        func append(_ r: Ranked) {
            if let ei = engineIndex[key(r)], !placedEngine.contains(ei) {
                placedEngine.insert(ei)
                result.append(MergedCandidate(text: r.candidate.surface, readingCount: r.readingCount,
                                              origin: .both(engine[ei], r.candidate)))
            } else {
                result.append(MergedCandidate(text: r.candidate.surface, readingCount: r.readingCount,
                                              origin: .kotoscope(r.candidate)))
            }
        }

        // Rule 4.
        if let e0 = engine.first {
            let e0Reading = String(target.prefix(e0.readingCount))
            let e0Unconverted = KanaTransform.isUnconverted(e0.text, reading: e0Reading)
            if let top = promoted.firstIndex(where: {
                $0.readingCount >= e0.readingCount && ($0.tier == .learned || e0Unconverted)
                    && engineIndex[key($0)] != 0
            }) {
                append(promoted.remove(at: top))
            }
            if let dup = promoted.firstIndex(where: { engineIndex[key($0)] == 0 }) {
                append(promoted.remove(at: dup))
            } else {
                placedEngine.insert(0)
                result.append(MergedCandidate(text: e0.text, readingCount: e0.readingCount, origin: .engine(e0)))
            }
        }
        // Rule 5.
        promoted.forEach(append)

        // Rule 6.
        var annotateInPlace: [Int: KotoScopeCandidate] = [:]
        var inserts: [Ranked] = []
        for r in supplementary {
            if let ei = engineIndex[key(r)] {
                if let placed = result.firstIndex(where: { $0.engineCandidate?.id == engine[ei].id }) {
                    if case .engine(let e) = result[placed].origin {
                        result[placed].origin = .both(e, r.candidate)
                    }
                } else if annotateInPlace[ei] == nil {
                    annotateInPlace[ei] = r.candidate
                }
            } else {
                inserts.append(r)
            }
        }
        var emittedEngine = placedEngine.contains(0) ? 1 : 0
        var inserted = false
        for (i, e) in engine.enumerated() where !placedEngine.contains(i) {
            if !inserted, emittedEngine >= supplementaryOffset {
                inserts.forEach(append)
                inserted = true
            }
            if let k = annotateInPlace[i] {
                result.append(MergedCandidate(text: e.text, readingCount: e.readingCount, origin: .both(e, k)))
            } else {
                result.append(MergedCandidate(text: e.text, readingCount: e.readingCount, origin: .engine(e)))
            }
            emittedEngine += 1
        }
        if !inserted { inserts.forEach(append) }
        return result
    }
}
