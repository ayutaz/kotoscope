/// The kana-kanji conversion engine used for composition (AzooKey in production).
///
/// The engine owns the composing buffer (romaji → kana, cursor) and the conversion lattice.
/// All counts are in `Character`s of `reading`.
public protocol KanaKanjiEngine: AnyObject {
    /// Displayed kana of the composing text (romaji already converted where possible).
    var reading: String { get }
    /// Caret position within `reading`.
    var cursor: Int { get }
    /// Keys as typed (romaji), for F9/F10.
    var rawInput: String { get }

    /// Insert typed text at the cursor (romaji → kana conversion applies).
    func insert(_ text: String)
    func deleteBackward()
    func moveCursor(by offset: Int)
    /// Drop the whole composition without learning.
    func clear()

    /// Candidates for converting the first `targetCount` characters of `reading`
    /// (nil: let the engine choose — first clause candidates followed by whole-text candidates).
    func candidates(targetCount: Int?) -> [EngineCandidate]
    /// Candidates that convert the whole `reading` (live conversion).
    func wholeCandidates() -> [EngineCandidate]
    /// Commit `candidate` (from the latest `candidates`/`wholeCandidates` call): removes the
    /// reading it consumed and, if `learn`, updates the engine's learning memory.
    func complete(_ candidate: EngineCandidate, learn: Bool)
    /// Remove the first `count` reading characters without learning (KotoScope candidate committed).
    func completeReading(count: Int)
    /// Persist pending learning data (on deactivation).
    func flushLearning()
}
