import Foundation
import KanaKanjiConverterModuleWithDefaultDictionary
import KotoScopeIMECore

public enum AzooKeyEngineError: Error, Equatable {
    /// The dictionary directory (with `louds/`) does not exist.
    case dictionaryNotFound(String)
    case memoryDirectoryUnavailable(String)
}

/// `KanaKanjiEngine` backed by AzooKeyKanaKanjiConverter (Zenzai disabled).
///
/// Not thread-safe; the IME uses it on the main thread only.
public final class AzooKeyEngine: KanaKanjiEngine {
    /// Name of the dictionary directory inside `KotoScope.app/Contents/Resources`
    /// (copied from AzooKey's default dictionary by `scripts/build-app.sh`).
    public static let bundledDictionaryDirectoryName = "AzooKeyDictionary"

    private let converter: KanaKanjiConverter
    private let memoryDirectory: URL
    private var composing = ComposingText()
    /// AzooKey candidates returned since the last buffer change, by `EngineCandidate.id`.
    private var issued: [Int: Candidate] = [:]
    private var nextID = 0

    /// - Parameters:
    ///   - dictionaryDirectory: AzooKey dictionary (`louds/`, `p/`, `cb/`, `mm.binary`).
    ///   - memoryDirectory: where AzooKey stores its learning memory (created if missing).
    public init(dictionaryDirectory: URL, memoryDirectory: URL) throws {
        let louds = dictionaryDirectory.appendingPathComponent("louds", isDirectory: true)
        var isDir: ObjCBool = false
        guard FileManager.default.fileExists(atPath: louds.path, isDirectory: &isDir), isDir.boolValue else {
            throw AzooKeyEngineError.dictionaryNotFound(dictionaryDirectory.path)
        }
        do {
            try FileManager.default.createDirectory(at: memoryDirectory, withIntermediateDirectories: true)
        } catch {
            throw AzooKeyEngineError.memoryDirectoryUnavailable("\(memoryDirectory.path): \(error)")
        }
        converter = KanaKanjiConverter(dictionaryURL: dictionaryDirectory, preloadDictionary: false)
        self.memoryDirectory = memoryDirectory
    }

    private var options: ConvertRequestOptions {
        ConvertRequestOptions(
            N_best: 10,
            requireJapanesePrediction: .disabled,
            requireEnglishPrediction: .disabled,
            keyboardLanguage: .ja_JP,
            englishCandidateInRoman2KanaInput: false,
            fullWidthRomanCandidate: true,
            halfWidthKanaCandidate: false,
            learningType: .inputAndOutput,
            memoryDirectoryURL: memoryDirectory,
            sharedContainerURL: memoryDirectory,
            // The emoji dictionary has no license statement upstream, so it is not shipped.
            textReplacer: .empty,
            specialCandidateProviders: KanaKanjiConverter.defaultSpecialCandidateProviders,
            zenzaiMode: .off,
            metadata: .init(versionString: "KotoScope for macOS")
        )
    }

    // MARK: Buffer

    public var reading: String { composing.convertTarget }
    public var cursor: Int { composing.convertTargetCursorPosition }

    public var rawInput: String {
        String(composing.input.compactMap { element -> Character? in
            switch element.piece {
            case .character(let c): c
            case .key(_, let input, _): input
            case .compositionSeparator: nil
            }
        })
    }

    public func insert(_ text: String) {
        invalidate()
        composing.insertAtCursorPosition(text, inputStyle: .roman2kana)
    }

    public func deleteBackward() {
        invalidate()
        composing.deleteBackwardFromCursorPosition(count: 1)
        if composing.isEmpty { converter.stopComposition() }
    }

    public func moveCursor(by offset: Int) {
        invalidate()
        _ = composing.moveCursorFromCursorPosition(count: offset)
    }

    public func clear() {
        invalidate()
        composing.stopComposition()
        converter.stopComposition()
    }

    // MARK: Conversion

    public func candidates(targetCount: Int?) -> [EngineCandidate] {
        let target: ComposingText
        if let targetCount, targetCount < composing.convertTarget.count {
            var copy = composing
            _ = copy.moveCursorFromCursorPosition(count: max(1, targetCount) - copy.convertTargetCursorPosition)
            target = copy.prefixToCursorPosition()
        } else {
            var copy = composing
            _ = copy.moveCursorFromCursorPosition(count: copy.convertTarget.count - copy.convertTargetCursorPosition)
            target = copy
        }
        let result = converter.requestCandidates(target, options: options)
        let list: [Candidate]
        if targetCount == nil {
            // Same policy as azooKey-Desktop: first-clause candidates first, unless one of them
            // already covers the whole input.
            if result.firstClauseResults.contains(where: { Self.consumedCount($0, of: target) == target.convertTarget.count }) {
                list = result.mainResults
            } else {
                let seen = Set(result.firstClauseResults.map(\.text))
                list = result.firstClauseResults + result.mainResults.filter { !seen.contains($0.text) }
            }
        } else {
            list = result.mainResults
        }
        return register(list, of: target)
    }

    public func wholeCandidates() -> [EngineCandidate] {
        guard !composing.isEmpty else { return [] }
        let result = converter.requestCandidates(composing, options: options)
        return register(result.mainResults, of: composing).filter { $0.readingCount == composing.convertTarget.count }
    }

    public func complete(_ candidate: EngineCandidate, learn: Bool) {
        guard let c = issued[candidate.id] else {
            // Contract violation by the caller (stale handle). Keep the buffer consistent: consume the
            // same amount of reading, but do not learn from an object we cannot identify.
            assertionFailure("stale AzooKey candidate \(candidate)")
            completeReading(count: candidate.readingCount)
            return
        }
        if learn {
            converter.setCompletedData(c)
            converter.updateLearningData(c)
        }
        invalidate()
        composing.prefixComplete(composingCount: c.composingCount)
        moveCursorToEnd()
    }

    public func completeReading(count: Int) {
        invalidate()
        composing.prefixComplete(composingCount: .surfaceCount(count))
        moveCursorToEnd()
    }

    public func flushLearning() {
        converter.commitUpdateLearningData()
    }

    // MARK: Helpers

    private func moveCursorToEnd() {
        _ = composing.moveCursorFromCursorPosition(count: composing.convertTarget.count - composing.convertTargetCursorPosition)
        if composing.isEmpty { converter.stopComposition() }
    }

    private func invalidate() {
        issued.removeAll(keepingCapacity: true)
    }

    private static func consumedCount(_ c: Candidate, of text: ComposingText) -> Int {
        var copy = text
        copy.prefixComplete(composingCount: c.composingCount)
        return text.convertTarget.count - copy.convertTarget.count
    }

    private func register(_ list: [Candidate], of target: ComposingText) -> [EngineCandidate] {
        var seen = Set<String>()
        var out: [EngineCandidate] = []
        for c in list {
            let count = Self.consumedCount(c, of: target)
            guard count > 0, seen.insert("\(count)\u{0}\(c.text)").inserted else { continue }
            let id = nextID
            nextID += 1
            issued[id] = c
            out.append(EngineCandidate(text: c.text, readingCount: count, id: id))
        }
        return out
    }
}
