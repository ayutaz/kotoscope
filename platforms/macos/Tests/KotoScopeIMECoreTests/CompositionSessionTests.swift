import Testing
@testable import KotoScopeIMECore

@Suite("CompositionSession")
struct CompositionSessionTests {
    static let dictionary: [String: [String]] = [
        "かんじ": ["漢字", "感じ", "幹事"],
        "の": ["の", "野"],
        "せってい": ["設定"],
        "くばねてす": ["九羽根テス"],
    ]

    let normal = InputContextGuard().evaluate(
        InputContextSnapshot(clientBundleID: "com.apple.TextEdit", secureInputEnabled: false, secureInputOwnerBundleIDs: []))

    func make(live: Bool = false, provider: StubProvider? = nil, fullWidthSpace: Bool = false)
        -> (CompositionSession, TableEngine)
    {
        let engine = TableEngine(dictionary: Self.dictionary)
        var config = SessionConfiguration()
        config.liveConversion = live
        config.fullWidthSpace = fullWidthSpace
        let s = CompositionSession(engine: engine, provider: provider, configuration: config)
        s.updateContext(normal)
        return (s, engine)
    }

    @discardableResult
    func type(_ s: CompositionSession, _ text: String) -> SessionOutput {
        var last = SessionOutput.passthrough(mode: s.mode)
        for ch in text { last = s.handle(.character(String(ch))) }
        return last
    }

    // MARK: 入力と確定

    @Test func typingRomajiShowsKanaAsMarkedText() {
        let (s, _) = make()
        let out = type(s, "kanji")
        #expect(out.consumed)
        #expect(out.marked == [MarkedSegment(text: "かんじ", style: .input)])
        #expect(out.caret == 3)
        #expect(out.candidates == nil)
        #expect(s.phase == .composing)
    }

    @Test func enterCommitsKanaWhenLiveConversionIsOff() {
        let (s, e) = make()
        type(s, "kanji")
        let out = s.handle(.enter)
        #expect(out.commitText == "かんじ")
        #expect(out.marked.isEmpty)
        #expect(s.phase == .idle)
        #expect(e.reading.isEmpty)
    }

    @Test func liveConversionShowsAndCommitsFirstCandidate() {
        let (s, e) = make(live: true)
        let out = type(s, "kanji")
        #expect(out.marked == [MarkedSegment(text: "漢字", style: .input)])
        let commit = s.handle(.enter)
        #expect(commit.commitText == "漢字")
        #expect(e.completed.map(\.text) == ["漢字"])
        #expect(e.completed.map(\.learn) == [true])
    }

    @Test func liveConversionShowsKanaRightAfterBackspace() {
        let (s, _) = make(live: true)
        type(s, "kanjii")
        let out = s.handle(.backspace)
        #expect(out.marked == [MarkedSegment(text: "かんじ", style: .input)])
    }

    @Test func singleCharacterIsNotLiveConverted() {
        let (s, _) = make(live: true)
        let out = type(s, "no")
        #expect(out.marked == [MarkedSegment(text: "の", style: .input)])
    }

    @Test func backspaceToEmptyEndsComposition() {
        let (s, _) = make()
        type(s, "a")
        let out = s.handle(.backspace)
        #expect(out.consumed)
        #expect(out.marked.isEmpty)
        #expect(s.phase == .idle)
    }

    @Test func escapeCancelsComposition() {
        let (s, e) = make()
        type(s, "kanji")
        let out = s.handle(.escape)
        #expect(out.consumed)
        #expect(out.commitText == nil)
        #expect(out.marked.isEmpty)
        #expect(s.phase == .idle)
        #expect(e.reading.isEmpty)
    }

    @Test func functionKeysCommitTransformedText() {
        let cases: [(Int, String)] = [(6, "かんじ"), (7, "カンジ"), (8, "ｶﾝｼﾞ"), (9, "ｋａｎｊｉ"), (10, "kanji")]
        for (key, expected) in cases {
            let (s, _) = make()
            type(s, "kanji")
            let out = s.handle(.function(key))
            #expect(out.commitText == expected, "F\(key)")
            #expect(s.phase == .idle)
        }
    }

    // MARK: 変換と候補選択

    @Test func spaceStartsConversionWithCandidateWindow() {
        let (s, _) = make()
        type(s, "kanji")
        let out = s.handle(.space)
        #expect(s.phase == .selecting)
        #expect(out.marked == [MarkedSegment(text: "漢字", style: .focused)])
        #expect(out.candidates?.items.map(\.text) == ["漢字", "感じ", "幹事", "かんじ"])
        #expect(out.candidates?.selectedIndex == 0)
    }

    @Test func spaceAndArrowsMoveSelectionAndEnterCommits() {
        let (s, e) = make()
        type(s, "kanji")
        s.handle(.space)
        #expect(s.handle(.space).candidates?.selectedIndex == 1)
        #expect(s.handle(.down).candidates?.selectedIndex == 2)
        #expect(s.handle(.up).candidates?.selectedIndex == 1)
        #expect(s.handle(.space, modifiers: .shift).candidates?.selectedIndex == 0)
        #expect(s.handle(.up).candidates?.selectedIndex == 3)  // 先頭から上で末尾へ
        s.handle(.down)  // 末尾から下で先頭へ
        s.handle(.down)
        let out = s.handle(.enter)
        #expect(out.commitText == "感じ")
        #expect(out.candidates == nil)
        #expect(s.phase == .idle)
        #expect(e.completed.map(\.text) == ["感じ"])
    }

    @Test func numberKeySelectsOnCurrentPage() {
        let (s, _) = make()
        type(s, "kanji")
        s.handle(.space)
        let out = s.handle(.character("3"))
        #expect(out.commitText == "幹事")
        #expect(s.phase == .idle)
    }

    @Test func escapeFromSelectingReturnsToComposing() {
        let (s, _) = make()
        type(s, "kanji")
        s.handle(.space)
        let out = s.handle(.escape)
        #expect(s.phase == .composing)
        #expect(out.marked == [MarkedSegment(text: "かんじ", style: .input)])
        #expect(out.candidates == nil)
    }

    @Test func typingWhileSelectingCommitsAndStartsNewComposition() {
        let (s, _) = make()
        type(s, "kanji")
        s.handle(.space)
        s.handle(.space)
        let out = s.handle(.character("n"))
        #expect(out.commitText == "感じ")
        #expect(out.marked == [MarkedSegment(text: "n", style: .input)])
        #expect(s.phase == .composing)
    }

    @Test func clauseByClauseConversion() {
        let (s, e) = make()
        type(s, "kanjinosettei")
        var out = s.handle(.space)
        #expect(out.marked == [MarkedSegment(text: "漢字", style: .focused),
                               MarkedSegment(text: "のせってい", style: .unfocused)])
        out = s.handle(.enter)
        #expect(out.commitText == "漢字")
        #expect(s.phase == .selecting)
        #expect(out.marked == [MarkedSegment(text: "の", style: .focused),
                               MarkedSegment(text: "せってい", style: .unfocused)])
        out = s.handle(.right)  // → も文節確定して次へ
        #expect(out.commitText == "の")
        #expect(out.marked == [MarkedSegment(text: "設定", style: .focused)])
        out = s.handle(.enter)
        #expect(out.commitText == "設定")
        #expect(s.phase == .idle)
        #expect(e.completed.map(\.text) == ["漢字", "の", "設定"])
    }

    @Test func shiftArrowsResizeTheFocusedClause() {
        let (s, _) = make()
        type(s, "kanjinosettei")
        s.handle(.space)
        var out = s.handle(.left, modifiers: .shift)
        #expect(out.marked == [MarkedSegment(text: "かん", style: .focused),
                               MarkedSegment(text: "じのせってい", style: .unfocused)])
        out = s.handle(.right, modifiers: .shift)
        #expect(out.marked == [MarkedSegment(text: "漢字", style: .focused),
                               MarkedSegment(text: "のせってい", style: .unfocused)])
        #expect(out.candidates?.items.first?.text == "漢字")
        // 1 文字未満にはしない
        s.handle(.left, modifiers: .shift)
        s.handle(.left, modifiers: .shift)
        out = s.handle(.left, modifiers: .shift)
        #expect(out.marked.first?.text == "か")
    }

    @Test func shiftArrowFromComposingStartsSegmentEditing() {
        let (s, _) = make()
        type(s, "kanjinosettei")
        let out = s.handle(.left, modifiers: .shift)
        #expect(s.phase == .selecting)
        #expect(out.marked.first == MarkedSegment(text: "かんじのせって", style: .focused))
    }

    @Test func commitAllCommitsFocusedCandidateAndRemainder() {
        let (s, _) = make()
        type(s, "kanjinosettei")
        s.handle(.space)
        let out = s.commitAll()
        #expect(out.commitText == "漢字のせってい")
        #expect(out.marked.isEmpty)
        #expect(s.phase == .idle)
    }

    @Test func commitAllWhileComposingCommitsDisplayedText() {
        let (s, _) = make(live: true)
        type(s, "kanji")
        #expect(s.commitAll().commitText == "漢字")
        let (s2, _) = make()
        #expect(s2.commitAll().commitText == nil)
    }

    @Test func selectingCandidateByIndex() {
        let (s, _) = make()
        type(s, "kanji")
        s.handle(.space)
        let out = s.selectCandidate(at: 2)
        #expect(out.commitText == "幹事")
    }

    // MARK: KotoScope 候補の統合

    @Test func kotoscopeCandidatesAreMergedIntoConversion() {
        let p = StubProvider()
        p.add("Kubernetes", "くばねてす", "project:infra")
        let (s, e) = make(provider: p)
        type(s, "kubanetesu")
        let out = s.handle(.space)
        #expect(out.candidates?.items.map(\.text) == ["九羽根テス", "Kubernetes", "くばねてす"])
        #expect(out.candidates?.items[1].annotation == CandidateLayer.project("infra").label)
        s.handle(.down)
        let commit = s.handle(.enter)
        #expect(commit.commitText == "Kubernetes")
        #expect(p.commits.map(\.surface) == ["Kubernetes"])
        #expect(p.commits.map(\.reading) == ["くばねてす"])
        #expect(e.completedReadings == [5])
        #expect(e.completed.isEmpty)  // AzooKey 側の学習には KotoScope 候補を入れない
    }

    @Test func engineCandidateCommitIsAlsoReportedToKotoScope() {
        let p = StubProvider()
        let (s, _) = make(provider: p)
        type(s, "kanji")
        s.handle(.space)
        s.handle(.enter)
        #expect(p.commits.map(\.surface) == ["漢字"])
        #expect(p.commits.map(\.reading) == ["かんじ"])
    }

    @Test func liveConversionPrefersProjectTermOverUnconvertedKana() {
        let p = StubProvider()
        p.add("RAG", "らぐ", "project:ai")
        let (s, _) = make(live: true, provider: p)
        let out = type(s, "ragu")
        #expect(out.marked == [MarkedSegment(text: "RAG", style: .input)])
        let commit = s.handle(.enter)
        #expect(commit.commitText == "RAG")
        #expect(p.commits.map(\.surface) == ["RAG"])
    }

    @Test func prefixLookupsFindTermsAtTheStartOfTheTarget() {
        let p = StubProvider()
        p.add("RAG", "らぐ", "project:ai")
        let (s, _) = make(provider: p)
        type(s, "ragunasettei")
        let out = s.handle(.space)
        #expect(p.lookups == ["らぐなせってい", "らぐなせって", "らぐなせっ", "らぐなせ", "らぐな", "らぐ"])
        #expect(out.candidates?.items.map(\.text).contains("RAG") == true)
        let idx = out.candidates!.items.firstIndex { $0.text == "RAG" }!
        let commit = s.selectCandidate(at: idx)
        #expect(commit.commitText == "RAG")
        #expect(commit.marked.first?.text == "なせってい")
        #expect(s.phase == .selecting)
    }

    @Test func liveConversionDoesNotLookUpWhileRomajiIsPending() {
        let p = StubProvider()
        let (s, _) = make(live: true, provider: p)
        type(s, "ragunase")
        #expect(p.lookups == ["らぐ", "らぐな", "らぐなせ"])
    }

    @Test func prefixLookupsAreCapped() {
        let p = StubProvider()
        let engine = TableEngine(dictionary: [:])
        var config = SessionConfiguration()
        config.maxPrefixLookups = 3
        config.liveConversion = false
        let s = CompositionSession(engine: engine, provider: p, configuration: config)
        s.updateContext(normal)
        type(s, "ragunasettei")
        s.handle(.space)
        #expect(p.lookups == ["らぐなせってい", "らぐなせって", "らぐなせっ"])
    }

    @Test func providerErrorsAreReportedAndConversionContinues() {
        let p = StubProvider()
        p.failure = StubError()
        let (s, _) = make(provider: p)
        var reported: [any Error] = []
        s.onProviderError = { reported.append($0) }
        type(s, "kanji")
        let out = s.handle(.space)
        #expect(out.candidates?.items.first?.text == "漢字")
        #expect(reported.count == 1)  // 最初の失敗で、その変換の残りの問い合わせは止める
        #expect(p.lookups.count == 1)
    }

    @Test func learningIsSuppressedWhenContextIsNotNormal() {
        let p = StubProvider()
        let (s, e) = make(provider: p)
        s.updateContext(InputContextGuard().evaluate(
            InputContextSnapshot(clientBundleID: nil, secureInputEnabled: false, secureInputOwnerBundleIDs: [])))
        type(s, "kanji")
        s.handle(.space)
        s.handle(.enter)
        #expect(p.commits.isEmpty)
        #expect(e.completed.map(\.learn) == [false])
    }

    @Test func updateContextForwardsAppAndSensitivityToProvider() {
        let p = StubProvider()
        let (s, _) = make(provider: p)
        #expect(p.contexts.last?.app == "com.apple.TextEdit")
        #expect(p.contexts.last?.sensitivity == .normal)
        s.updateContext(InputContextGuard().evaluate(InputContextSnapshot(
            clientBundleID: "com.apple.Safari", secureInputEnabled: true, secureInputOwnerBundleIDs: ["com.apple.Safari"])))
        #expect(p.contexts.last?.sensitivity == .sensitive)
    }

    @Test func passthroughContextNeverComposes() {
        let p = StubProvider()
        let (s, e) = make(provider: p)
        s.updateContext(InputContextGuard().evaluate(InputContextSnapshot(
            clientBundleID: "com.apple.Safari", secureInputEnabled: true, secureInputOwnerBundleIDs: ["com.apple.Safari"])))
        let out = type(s, "kanji")
        #expect(!out.consumed)
        #expect(e.reading.isEmpty)
        #expect(p.lookups.isEmpty)
    }

    @Test func passthroughContextCommitsPendingCompositionFirst() {
        let (s, _) = make()
        type(s, "kanji")
        s.updateContext(InputContextGuard().evaluate(InputContextSnapshot(
            clientBundleID: "com.apple.Safari", secureInputEnabled: true, secureInputOwnerBundleIDs: ["com.apple.Safari"])))
        let out = s.handle(.character("a"))
        #expect(out.consumed == false)
        #expect(out.commitText == "かんじ")
        #expect(s.phase == .idle)
    }

    // MARK: モードと修飾キー

    @Test func eisuAndKanaKeysSwitchModes() {
        let (s, _) = make()
        var out = s.handle(.eisu)
        #expect(out.consumed)
        #expect(out.mode == .roman)
        #expect(!s.handle(.character("a")).consumed)  // 英字モードは素通し
        out = s.handle(.kana)
        #expect(out.consumed)
        #expect(out.mode == .japanese)
        #expect(type(s, "a").consumed)
    }

    @Test func eisuWhileComposingCommitsThenSwitches() {
        let (s, _) = make()
        type(s, "kanji")
        let out = s.handle(.eisu)
        #expect(out.commitText == "かんじ")
        #expect(out.mode == .roman)
        #expect(s.phase == .idle)
    }

    @Test func commandShortcutsPassThrough() {
        let (s, _) = make()
        #expect(!s.handle(.character("c"), modifiers: .command).consumed)
        type(s, "ka")
        #expect(!s.handle(.unknown, modifiers: .command).consumed)
        #expect(s.phase == .composing)
    }

    @Test func controlKeysAreSwallowedWhileComposing() {
        let (s, _) = make()
        #expect(!s.handle(.unknown, modifiers: .control).consumed)
        type(s, "ka")
        #expect(s.handle(.unknown, modifiers: .control).consumed)
    }

    @Test func idleSpecialKeysPassThrough() {
        let (s, _) = make()
        for key: IMEKey in [.enter, .backspace, .left, .right, .up, .down, .tab, .escape, .delete] {
            #expect(!s.handle(key).consumed, "\(key)")
        }
    }

    @Test func spaceWhenIdleInsertsConfiguredWidth() {
        let (half, _) = make()
        #expect(half.handle(.space).commitText == " ")
        let (full, _) = make(fullWidthSpace: true)
        #expect(full.handle(.space).commitText == "　")
        #expect(full.handle(.space, modifiers: .shift).commitText == " ")
    }

    @Test func modeChangeFromOutsideCommitsComposition() {
        let (s, _) = make()
        type(s, "kanji")
        let out = s.setMode(.roman)
        #expect(out.commitText == "かんじ")
        #expect(s.mode == .roman)
    }

    @Test func deactivateFlushesLearning() {
        let (s, e) = make()
        type(s, "kanji")
        _ = s.commitAll()
        s.flushLearning()
        #expect(e.flushCount == 1)
    }
}
