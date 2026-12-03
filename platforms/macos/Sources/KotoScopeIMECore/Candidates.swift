/// Dictionary layer of a KotoScope candidate, parsed from `CandidateDTO.source`
/// (the Rust `Layer` display form: `kind` or `kind:scope`).
public enum CandidateLayer: Equatable, Hashable, Sendable {
    case global
    case role(String)
    case team(String)
    case app(String)
    case project(String)
    case document(String)
    case user
    case temporary
    /// Produced by a kana-kanji engine rather than a KotoScope dictionary.
    case engine
    case other(String)

    public init(source: String) {
        let parts = source.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
        let kind = String(parts[0])
        let scope = parts.count == 2 ? String(parts[1]) : nil
        switch (kind, scope) {
        case ("global", nil): self = .global
        case ("user", nil): self = .user
        case ("temporary", nil): self = .temporary
        case ("engine", nil): self = .engine
        case let ("role", s?) where !s.isEmpty: self = .role(s)
        case let ("team", s?) where !s.isEmpty: self = .team(s)
        case let ("app", s?) where !s.isEmpty: self = .app(s)
        case let ("project", s?) where !s.isEmpty: self = .project(s)
        case let ("document", s?) where !s.isEmpty: self = .document(s)
        default: self = .other(source)
        }
    }

    /// How strongly the merger may promote candidates of this layer (see README "候補統合の規則").
    public enum Tier: Int, Comparable, Sendable {
        /// The user explicitly chose / registered this word (user layer).
        case learned = 0
        /// Dictionaries tied to the active context (project, document, app, team, session).
        case contextual = 1
        /// Broad dictionaries (global, role) and unknown layers.
        case supplementary = 2

        public static func < (lhs: Tier, rhs: Tier) -> Bool { lhs.rawValue < rhs.rawValue }
    }

    public var tier: Tier {
        switch self {
        case .user: .learned
        case .project, .document, .app, .team, .temporary: .contextual
        case .global, .role, .engine, .other: .supplementary
        }
    }

    /// Short label shown next to the candidate in the candidate window.
    public var label: String {
        switch self {
        case .global: "KotoScope"
        case .role(let r): "職種:\(r)"
        case .team(let t): "チーム:\(t)"
        case .app: "アプリ"
        case .project(let p): "PJ:\(p)"
        case .document: "文書"
        case .user: "ユーザー"
        case .temporary: "直近"
        case .engine: "変換"
        case .other(let s): s
        }
    }
}

/// A candidate returned by the KotoScope engine.
public struct KotoScopeCandidate: Equatable, Sendable {
    public var surface: String
    public var reading: String
    public var layer: CandidateLayer
    public var score: Float
    public var annotation: String?

    public init(dto: CandidateDTO) {
        surface = dto.surface
        reading = dto.reading
        layer = CandidateLayer(source: dto.source)
        score = dto.score
        annotation = dto.annotation
    }
}

/// A candidate produced by the kana-kanji engine (AzooKey). `readingCount` is the number of
/// characters of the composing reading (from its start) this candidate consumes when committed.
public struct EngineCandidate: Equatable, Hashable, Sendable {
    public var text: String
    public var readingCount: Int
    /// Opaque handle the engine uses to find its own candidate object again (learning).
    public var id: Int

    public init(text: String, readingCount: Int, id: Int) {
        self.text = text
        self.readingCount = readingCount
        self.id = id
    }
}

/// One row of the merged candidate list.
public struct MergedCandidate: Equatable, Sendable {
    public enum Origin: Equatable, Sendable {
        case engine(EngineCandidate)
        case kotoscope(KotoScopeCandidate)
        /// Same surface and reading length from both sources.
        case both(EngineCandidate, KotoScopeCandidate)
    }

    public var text: String
    public var readingCount: Int
    public var origin: Origin

    public var engineCandidate: EngineCandidate? {
        switch origin {
        case .engine(let e), .both(let e, _): e
        case .kotoscope: nil
        }
    }

    public var kotoscopeCandidate: KotoScopeCandidate? {
        switch origin {
        case .kotoscope(let k), .both(_, let k): k
        case .engine: nil
        }
    }

    /// Label for the candidate window (KotoScope layer), nil for plain engine candidates.
    public var annotation: String? {
        kotoscopeCandidate.map { $0.annotation ?? $0.layer.label }
    }
}
