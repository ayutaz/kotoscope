/// Japanese / direct (roman) input mode of the IME.
public enum InputMode: String, Sendable {
    case japanese
    case roman
}

public struct SessionConfiguration: Sendable {
    /// Show the engine's best whole-text conversion while typing (azooKey "ライブ変換").
    public var liveConversion = true
    /// Space when idle in Japanese mode inserts U+3000 (Shift+Space inserts U+0020).
    public var fullWidthSpace = false
    /// Candidates per page (number keys 1–9 select on the current page).
    public var pageSize = 9
    /// `limit` of each KotoScope lookup.
    public var lookupLimit = 10
    /// Maximum exact lookups per conversion (target, then shorter prefixes of it).
    public var maxPrefixLookups = 8
    /// Shortest prefix looked up (unless the whole target is shorter).
    public var minPrefixLength = 2
    public var merger = CandidateMerger()

    public init() {}
}

public struct MarkedSegment: Equatable, Sendable {
    public enum Style: Equatable, Sendable {
        /// Raw input / live conversion (underlined).
        case input
        /// The clause being converted (thick underline / highlight).
        case focused
        /// Other clauses.
        case unfocused
    }

    public var text: String
    public var style: Style

    public init(text: String, style: Style) {
        self.text = text
        self.style = style
    }
}

public struct CandidateRow: Equatable, Sendable {
    public var text: String
    public var annotation: String?
}

public struct CandidateListView: Equatable, Sendable {
    public var items: [CandidateRow]
    public var selectedIndex: Int
    public var pageSize: Int

    public var pageStart: Int { (selectedIndex / max(1, pageSize)) * max(1, pageSize) }
    public var pageItems: ArraySlice<CandidateRow> {
        items[pageStart..<min(items.count, pageStart + pageSize)]
    }
}

/// What the front-end must do after a key.
public struct SessionOutput: Equatable, Sendable {
    /// false → give the key to the application unchanged (after inserting `commitText`, if any).
    public var consumed: Bool
    /// Text to insert into the application (before showing `marked`).
    public var commitText: String?
    /// Marked (composing) text; empty = no composition.
    public var marked: [MarkedSegment]
    /// Caret within the marked text, in `Character`s.
    public var caret: Int
    /// Candidate window to show; nil = hide.
    public var candidates: CandidateListView?
    public var mode: InputMode

    public static func passthrough(mode: InputMode) -> SessionOutput {
        SessionOutput(consumed: false, commitText: nil, marked: [], caret: 0, candidates: nil, mode: mode)
    }
}

public enum SessionPhase: Equatable, Sendable {
    case idle
    case composing
    case selecting
}

/// Composition state machine: keys → marked text, candidates and commits.
/// IMK-independent; the InputController only applies `SessionOutput` to the client.
public final class CompositionSession {
    public let engine: any KanaKanjiEngine
    public let provider: (any KotoScopeCandidateProvider)?
    public var configuration: SessionConfiguration
    public private(set) var mode: InputMode = .japanese
    public private(set) var phase: SessionPhase = .idle
    public private(set) var decision: InputContextDecision = InputContextGuard.initial
    /// Called when the KotoScope provider fails. Conversion continues with engine candidates only.
    public var onProviderError: ((any Error) -> Void)?

    private var lastEditWasDelete = false
    private var liveCandidate: MergedCandidate?
    private var candidates: [MergedCandidate] = []
    private var selectedIndex = 0

    public init(engine: any KanaKanjiEngine, provider: (any KotoScopeCandidateProvider)?,
                configuration: SessionConfiguration = SessionConfiguration())
    {
        self.engine = engine
        self.provider = provider
        self.configuration = configuration
    }

    // MARK: Context

    /// Apply the latest `InputContextGuard` decision (focus change / secure input change).
    public func updateContext(_ newDecision: InputContextDecision) {
        let changed = newDecision.app != decision.app || newDecision.sensitivity != decision.sensitivity
        decision = newDecision
        guard changed, let provider else { return }
        do {
            try provider.setContext(app: newDecision.app, sensitivity: newDecision.sensitivity)
        } catch {
            report(error)
        }
    }

    // MARK: Keys

    @discardableResult
    public func handle(_ key: IMEKey, modifiers: KeyModifiers = []) -> SessionOutput {
        if decision.passthrough {
            // Never compose in password fields. Flush whatever was pending, then pass the key on.
            guard phase != .idle else { return .passthrough(mode: mode) }
            var out = commitAll()
            out.consumed = false
            return out
        }
        if modifiers.contains(.command) { return .passthrough(mode: mode) }

        switch mode {
        case .roman:
            switch key {
            case .kana:
                mode = .japanese
                return output()
            case .eisu:
                return output()
            default:
                return .passthrough(mode: mode)
            }
        case .japanese:
            if modifiers.contains(.control), key == .unknown {
                return phase == .idle ? .passthrough(mode: mode) : output()
            }
            switch phase {
            case .idle: return handleIdle(key, modifiers)
            case .composing: return handleComposing(key, modifiers)
            case .selecting: return handleSelecting(key, modifiers)
            }
        }
    }

    private func handleIdle(_ key: IMEKey, _ modifiers: KeyModifiers) -> SessionOutput {
        switch key {
        case .character(let c):
            if modifiers.contains(.option) { return .passthrough(mode: mode) }
            insert(c)
            return output()
        case .space:
            let full = configuration.fullWidthSpace && !modifiers.contains(.shift)
            return output(commit: full ? "\u{3000}" : " ")
        case .eisu:
            mode = .roman
            return output()
        case .kana:
            return output()
        default:
            return .passthrough(mode: mode)
        }
    }

    private func handleComposing(_ key: IMEKey, _ modifiers: KeyModifiers) -> SessionOutput {
        switch key {
        case .character(let c):
            if modifiers.contains(.option) { return output() }
            insert(c)
            return output()
        case .backspace:
            deleteBackward()
            return output()
        case .enter:
            return output(commit: commitAllText())
        case .escape:
            resetToIdle()
            return output()
        case .space:
            beginSelecting(targetCount: nil)
            return output()
        case .down:
            beginSelecting(targetCount: nil)
            return output()
        case .left where modifiers.contains(.shift):
            editSegment(-1)
            return output()
        case .right where modifiers.contains(.shift):
            editSegment(1)
            return output()
        case .left:
            engine.moveCursor(by: -1)
            refreshComposing()
            return output()
        case .right:
            engine.moveCursor(by: 1)
            refreshComposing()
            return output()
        case .function(let n):
            guard let text = KanaTransform.apply(functionKey: n, reading: engine.reading, raw: engine.rawInput) else {
                return output()
            }
            resetToIdle()
            return output(commit: text)
        case .eisu:
            let text = commitAllText()
            mode = .roman
            return output(commit: text)
        default:
            return output()
        }
    }

    private func handleSelecting(_ key: IMEKey, _ modifiers: KeyModifiers) -> SessionOutput {
        switch key {
        case .space where modifiers.contains(.shift), .up:
            moveSelection(by: -1, wrap: true)
            return output()
        case .space, .down:
            moveSelection(by: 1, wrap: true)
            return output()
        case .pageUp:
            moveSelection(by: -configuration.pageSize, wrap: false)
            return output()
        case .pageDown:
            moveSelection(by: configuration.pageSize, wrap: false)
            return output()
        case .left where modifiers.contains(.shift):
            editSegment(-1)
            return output()
        case .right where modifiers.contains(.shift):
            editSegment(1)
            return output()
        case .enter, .right:
            return output(commit: commitSelectedSegment())
        case .escape:
            phase = .composing
            candidates = []
            refreshComposing()
            return output()
        case .backspace:
            phase = .composing
            candidates = []
            deleteBackward()
            return output()
        case .character(let c):
            if let digit = Int(c), (1...9).contains(digit) {
                let view = currentListView()
                let index = view.pageStart + digit - 1
                guard index < candidates.count, digit <= configuration.pageSize else { return output() }
                selectedIndex = index
                return output(commit: commitSelectedSegment())
            }
            let text = commitAllText()
            insert(c)
            return output(commit: text)
        case .function(let n):
            guard let text = KanaTransform.apply(functionKey: n, reading: engine.reading, raw: engine.rawInput) else {
                return output()
            }
            resetToIdle()
            return output(commit: text)
        case .eisu:
            let text = commitAllText()
            mode = .roman
            return output(commit: text)
        default:
            return output()
        }
    }

    // MARK: Public operations for the front-end

    /// Commit everything (IMK `commitComposition`, focus loss, mode change).
    public func commitAll() -> SessionOutput {
        guard phase != .idle else { return output() }
        return output(commit: commitAllText())
    }

    /// Commit the candidate at `index` (mouse click in the candidate window).
    public func selectCandidate(at index: Int) -> SessionOutput {
        guard phase == .selecting, candidates.indices.contains(index) else { return output() }
        selectedIndex = index
        return output(commit: commitSelectedSegment())
    }

    /// Switch mode from the input menu. Pending composition is committed first.
    public func setMode(_ newMode: InputMode) -> SessionOutput {
        let text = (newMode != mode && phase != .idle) ? commitAllText() : nil
        mode = newMode
        return output(commit: text)
    }

    /// Drop the composition without committing (e.g. client went away).
    public func cancel() {
        resetToIdle()
    }

    public func flushLearning() {
        engine.flushLearning()
    }

    // MARK: Composition

    private func insert(_ text: String) {
        engine.insert(text)
        lastEditWasDelete = false
        phase = engine.reading.isEmpty ? .idle : .composing
        refreshComposing()
    }

    private func deleteBackward() {
        engine.deleteBackward()
        lastEditWasDelete = true
        if engine.reading.isEmpty {
            resetToIdle()
        } else {
            phase = .composing
            refreshComposing()
        }
    }

    private func refreshComposing() {
        liveCandidate = nil
        let reading = engine.reading
        guard configuration.liveConversion, !lastEditWasDelete, reading.count > 1, engine.cursor == reading.count
        else { return }
        let whole = engine.wholeCandidates()
        // Romaji still pending at the end (e.g. "らg"): the reading is not final, skip the lookup.
        let pendingRomaji = reading.last.map { $0.isASCII && $0.isLetter } ?? false
        let kotoscope = pendingRomaji ? [] : lookup(readings: [reading])
        liveCandidate = configuration.merger.merge(engine: whole, kotoscope: kotoscope, targetReading: reading)
            .first { $0.readingCount == reading.count }
    }

    private func resetToIdle() {
        engine.clear()
        phase = .idle
        liveCandidate = nil
        candidates = []
        selectedIndex = 0
        lastEditWasDelete = false
    }

    // MARK: Conversion

    private func beginSelecting(targetCount: Int?) {
        let reading = engine.reading
        let count = min(targetCount ?? reading.count, reading.count)
        let target = String(reading.prefix(count))
        let engineCandidates = engine.candidates(targetCount: targetCount)
        let minLength = min(configuration.minPrefixLength, target.count)
        let prefixes = target.count < 1 ? [] : stride(from: target.count, through: max(1, minLength), by: -1)
            .prefix(configuration.maxPrefixLookups)
            .map { String(target.prefix($0)) }
        let kotoscope = lookup(readings: Array(prefixes))
        let merged = configuration.merger.merge(engine: engineCandidates, kotoscope: kotoscope, targetReading: target)
        guard !merged.isEmpty else { return }
        candidates = merged
        selectedIndex = 0
        phase = .selecting
    }

    /// Exact lookups for each reading, in order. Stops at the first provider error (reported).
    private func lookup(readings: [String]) -> [KotoScopeCandidate] {
        guard let provider else { return [] }
        var result: [KotoScopeCandidate] = []
        for reading in readings {
            do {
                result += try provider.lookup(reading: reading, prefix: false, limit: configuration.lookupLimit)
            } catch {
                report(error)
                break
            }
        }
        return result
    }

    private func editSegment(_ delta: Int) {
        let reading = engine.reading
        guard !reading.isEmpty else { return }
        let current = (phase == .selecting && candidates.indices.contains(selectedIndex))
            ? candidates[selectedIndex].readingCount : reading.count
        let newCount = min(max(1, current + delta), reading.count)
        beginSelecting(targetCount: newCount)
    }

    private func moveSelection(by delta: Int, wrap: Bool) {
        guard !candidates.isEmpty else { return }
        let n = candidates.count
        let next = selectedIndex + delta
        selectedIndex = wrap ? ((next % n) + n) % n : min(max(0, next), n - 1)
    }

    /// Commit the selected candidate for the focused clause; continue with the rest, if any.
    private func commitSelectedSegment() -> String? {
        guard candidates.indices.contains(selectedIndex) else { return nil }
        let candidate = candidates[selectedIndex]
        commit(candidate)
        if engine.reading.isEmpty {
            resetToIdle()
        } else {
            beginSelecting(targetCount: nil)
            if phase != .selecting {
                phase = .composing
                refreshComposing()
            }
        }
        return candidate.text
    }

    /// Text currently shown, committed as-is (selected clause + remaining kana, or live/kana text).
    private func commitAllText() -> String? {
        let text: String
        switch phase {
        case .idle:
            return nil
        case .composing:
            if let live = liveCandidate {
                text = live.text
                commit(live)
            } else {
                text = engine.reading
            }
        case .selecting:
            guard candidates.indices.contains(selectedIndex) else {
                text = engine.reading
                break
            }
            let selected = candidates[selectedIndex]
            commit(selected)
            text = selected.text + engine.reading
        }
        resetToIdle()
        return text
    }

    /// Consume the candidate's reading from the engine and record learning if allowed.
    private func commit(_ candidate: MergedCandidate) {
        let reading = String(engine.reading.prefix(candidate.readingCount))
        let learn = decision.allowsLearning
        if let e = candidate.engineCandidate {
            engine.complete(e, learn: learn)
        } else {
            engine.completeReading(count: candidate.readingCount)
        }
        guard learn, let provider else { return }
        do {
            try provider.commit(reading: reading, surface: candidate.text)
        } catch {
            report(error)
        }
    }

    private func report(_ error: any Error) {
        onProviderError?(error)
    }

    // MARK: Output

    private func currentListView() -> CandidateListView {
        CandidateListView(items: candidates.map { CandidateRow(text: $0.text, annotation: $0.annotation) },
                          selectedIndex: selectedIndex, pageSize: configuration.pageSize)
    }

    private func output(consumed: Bool = true, commit: String? = nil) -> SessionOutput {
        var out = SessionOutput(consumed: consumed, commitText: commit, marked: [], caret: 0, candidates: nil, mode: mode)
        switch phase {
        case .idle:
            break
        case .composing:
            if let live = liveCandidate {
                out.marked = [MarkedSegment(text: live.text, style: .input)]
                out.caret = live.text.count
            } else {
                out.marked = [MarkedSegment(text: engine.reading, style: .input)]
                out.caret = engine.cursor
            }
        case .selecting:
            let selected = candidates[selectedIndex]
            let rest = String(engine.reading.dropFirst(selected.readingCount))
            out.marked = [MarkedSegment(text: selected.text, style: .focused)]
            if !rest.isEmpty { out.marked.append(MarkedSegment(text: rest, style: .unfocused)) }
            out.caret = selected.text.count
            out.candidates = currentListView()
        }
        return out
    }
}
