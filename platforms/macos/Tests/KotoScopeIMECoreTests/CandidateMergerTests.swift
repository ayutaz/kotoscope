import Testing
@testable import KotoScopeIMECore

@Suite("CandidateMerger")
struct CandidateMergerTests {
    let merger = CandidateMerger(maxPromoted: 3, supplementaryOffset: 5)

    func engine(_ texts: [String], readingCount: Int) -> [EngineCandidate] {
        texts.enumerated().map { EngineCandidate(text: $1, readingCount: readingCount, id: $0) }
    }

    func ks(_ surface: String, _ reading: String, _ source: String, score: Float = 1) -> KotoScopeCandidate {
        KotoScopeCandidate(dto: CandidateDTO(surface: surface, reading: reading, annotation: nil, source: source, score: score))
    }

    @Test func withoutKotoScopeCandidatesEngineOrderIsKept() {
        let e = engine(["漢字", "感じ", "幹事"], readingCount: 3)
        let m = merger.merge(engine: e, kotoscope: [], targetReading: "かんじ")
        #expect(m.map(\.text) == ["漢字", "感じ", "幹事"])
        #expect(m.allSatisfy { $0.annotation == nil })
    }

    @Test func projectCandidateGoesRightAfterEngineFirst() {
        let e = engine(["九羽根テス", "くばねてす", "クバネテス"], readingCount: 5)
        let m = merger.merge(engine: e, kotoscope: [ks("Kubernetes", "くばねてす", "project:infra")],
                             targetReading: "くばねてす")
        #expect(m.map(\.text) == ["九羽根テス", "Kubernetes", "くばねてす", "クバネテス"])
        #expect(m[1].annotation == CandidateLayer.project("infra").label)
    }

    @Test func projectCandidateTakesTopWhenEngineFirstIsUnconvertedKana() {
        for first in ["くばねてす", "クバネテス"] {
            let e = engine([first, "九羽根テス"], readingCount: 5)
            let m = merger.merge(engine: e, kotoscope: [ks("Kubernetes", "くばねてす", "project:infra")],
                                 targetReading: "くばねてす")
            #expect(m.first?.text == "Kubernetes", "engine first = \(first)")
            #expect(m.dropFirst().first?.text == first)
        }
    }

    @Test func userLayerCandidateTakesTopWhenItCoversAtLeastEngineFirst() {
        let e = engine(["楽", "ラグ"], readingCount: 2)
        let m = merger.merge(engine: e, kotoscope: [ks("RAG", "らぐ", "user")], targetReading: "らぐ")
        #expect(m.map(\.text) == ["RAG", "楽", "ラグ"])
    }

    @Test func userLayerCandidateShorterThanEngineFirstDoesNotPushItDown() {
        // AzooKey の第1候補は読み全体（5文字）、ユーザー層は先頭 2 文字だけ → 第1候補は動かさない
        let e = engine(["楽な設定"], readingCount: 5)
        let m = merger.merge(engine: e, kotoscope: [ks("RAG", "らぐ", "user")], targetReading: "らぐなせってい")
        #expect(m.map(\.text) == ["楽な設定", "RAG"])
        #expect(m[1].readingCount == 2)
    }

    @Test func duplicateSurfaceIsMergedAtTheBetterPosition() {
        let e = engine(["九羽根テス", "くばねてす", "Kubernetes"], readingCount: 5)
        let m = merger.merge(engine: e, kotoscope: [ks("Kubernetes", "くばねてす", "project:infra")],
                             targetReading: "くばねてす")
        #expect(m.map(\.text) == ["九羽根テス", "Kubernetes", "くばねてす"])
        guard case .both(let ec, let kc) = m[1].origin else {
            Issue.record("expected merged origin, got \(m[1].origin)")
            return
        }
        #expect(ec.id == 2)
        #expect(kc.layer == .project("infra"))
    }

    @Test func duplicateOfEngineFirstStaysFirstAndGetsAnnotated() {
        let e = engine(["Kubernetes", "九羽根テス"], readingCount: 5)
        let m = merger.merge(engine: e, kotoscope: [ks("Kubernetes", "くばねてす", "project:infra")],
                             targetReading: "くばねてす")
        #expect(m.map(\.text) == ["Kubernetes", "九羽根テス"])
        #expect(m[0].annotation == CandidateLayer.project("infra").label)
    }

    @Test func sameSurfaceWithDifferentReadingLengthIsNotMerged() {
        let e = [EngineCandidate(text: "RAG", readingCount: 4, id: 0)]
        let m = merger.merge(engine: e, kotoscope: [ks("RAG", "らぐ", "project:p")], targetReading: "らぐらぐ")
        #expect(m.count == 2)
    }

    @Test func supplementaryCandidatesComeAfterEngineTopCandidates() {
        let e = engine(["a", "b", "c", "d", "e", "f", "g"], readingCount: 3)
        let m = merger.merge(engine: e, kotoscope: [ks("X", "かんじ", "global"), ks("Y", "かんじ", "role:engineer")],
                             targetReading: "かんじ")
        #expect(m.map(\.text) == ["a", "b", "c", "d", "e", "X", "Y", "f", "g"])
    }

    @Test func supplementaryDuplicateKeepsEnginePosition() {
        let e = engine(["a", "X", "c"], readingCount: 3)
        let m = merger.merge(engine: e, kotoscope: [ks("X", "かんじ", "global")], targetReading: "かんじ")
        #expect(m.map(\.text) == ["a", "X", "c"])
        #expect(m[1].annotation == CandidateLayer.global.label)
    }

    @Test func promotionIsCappedAndOverflowBecomesSupplementary() {
        let e = engine(["e0", "e1", "e2", "e3", "e4", "e5", "e6"], readingCount: 2)
        let k = (1...5).map { ks("p\($0)", "あい", "project:x") }
        let m = merger.merge(engine: e, kotoscope: k, targetReading: "あい")
        #expect(m.map(\.text) == ["e0", "p1", "p2", "p3", "e1", "e2", "e3", "e4", "p4", "p5", "e5", "e6"])
    }

    @Test func longerReadingMatchesArePromotedFirstThenProviderOrder() {
        let e = engine(["e0"], readingCount: 6)
        let k = [ks("短い", "らぐ", "project:x"), ks("長い", "らぐなせ", "project:x"), ks("短い2", "らぐ", "project:x")]
        let m = merger.merge(engine: e, kotoscope: k, targetReading: "らぐなせってい")
        #expect(m.map(\.text) == ["e0", "長い", "短い", "短い2"])
    }

    @Test func candidatesWhoseReadingIsNotAPrefixOfTheTargetAreDropped() {
        let e = engine(["e0"], readingCount: 3)
        let k = [ks("X", "かんじょう", "project:x"), ks("Y", "かん", "project:x"), ks("Z", "", "project:x")]
        let m = merger.merge(engine: e, kotoscope: k, targetReading: "かんじ")
        #expect(m.map(\.text) == ["e0", "Y"])
    }

    @Test func katakanaReadingFromEngineIsNormalizedToHiragana() {
        let e = engine(["e0"], readingCount: 5)
        let m = merger.merge(engine: e, kotoscope: [ks("Kubernetes", "クバネテス", "project:x")],
                             targetReading: "くばねてす")
        #expect(m.map(\.text) == ["e0", "Kubernetes"])
        #expect(m[1].readingCount == 5)
    }

    @Test func emptyEngineListReturnsKotoScopeCandidatesInPriorityOrder() {
        let k = [ks("G", "あ", "global"), ks("P", "あ", "project:x"), ks("U", "あ", "user")]
        let m = merger.merge(engine: [], kotoscope: k, targetReading: "あ")
        #expect(m.map(\.text) == ["U", "P", "G"])
    }

    @Test func duplicatesAmongKotoScopeCandidatesKeepTheStrongestLayer() {
        let e = engine(["e0"], readingCount: 2)
        let k = [ks("RAG", "らぐ", "global"), ks("RAG", "らぐ", "project:x")]
        let m = merger.merge(engine: e, kotoscope: k, targetReading: "らぐ")
        #expect(m.map(\.text) == ["e0", "RAG"])
        #expect(m[1].annotation == CandidateLayer.project("x").label)
    }
}
