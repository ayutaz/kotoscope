import Foundation

/// Swift mirror of `crates/kotoscope-protocol` (JSON Request/Response).
///
/// Only the messages the macOS front-end uses are modelled as requests. The macOS IME composes
/// with its own kana-kanji engine (AzooKey) and asks the Rust engine for dictionary candidates,
/// so the Windows-only `key` request is intentionally absent; a `composition` response is
/// recognised but carries no payload here.
public enum WireProtocol {
    /// Must match `kotoscope_protocol::PROTOCOL_VERSION`.
    public static let version: UInt32 = 1
    /// Must match `kotoscope_protocol::MAX_FRAME_BYTES`.
    public static let maxMessageBytes = 1024 * 1024
}

/// Mirror of `kotoscope_core::InputSensitivity` (snake_case).
public enum InputSensitivity: String, Codable, Sendable, Equatable {
    case normal
    /// Password / secure input / explicitly marked sensitive.
    case sensitive
    /// The platform could not determine the field type (fail safe).
    case unknown

    public var allowsLearning: Bool { self == .normal }
    public var allowsContextCapture: Bool { self == .normal }
}

/// Mirror of `kotoscope_core::ErrorCode`. The Rust enum is append-only, so unknown codes are kept
/// as raw strings instead of failing the whole response.
public struct EngineErrorCode: RawRepresentable, Codable, Hashable, Sendable, CustomStringConvertible {
    public let rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public init(from decoder: any Decoder) throws {
        rawValue = try decoder.singleValueContainer().decode(String.self)
    }
    public func encode(to encoder: any Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(rawValue)
    }
    public var description: String { rawValue }

    public static let invalidInput = Self(rawValue: "invalid_input")
    public static let notFound = Self(rawValue: "not_found")
    public static let policyDenied = Self(rawValue: "policy_denied")
    public static let limitExceeded = Self(rawValue: "limit_exceeded")
    public static let io = Self(rawValue: "io")
    public static let storage = Self(rawValue: "storage")
    public static let parse = Self(rawValue: "parse")
    public static let unsupported = Self(rawValue: "unsupported")
    public static let conflict = Self(rawValue: "conflict")
    public static let `internal` = Self(rawValue: "internal")
}

/// Mirror of `kotoscope_protocol::LookupMode`.
public enum LookupMode: String, Codable, Sendable {
    case exact
    case prefix
}

/// Mirror of `kotoscope_protocol::CandidateDto`.
public struct CandidateDTO: Codable, Equatable, Sendable {
    public var surface: String
    public var reading: String
    /// Omitted from JSON when nil (serde `skip_serializing_if = "Option::is_none"`).
    public var annotation: String?
    /// Layer the candidate came from, e.g. "project:kotoscope", "user", "global".
    public var source: String
    public var score: Float

    public init(surface: String, reading: String, annotation: String?, source: String, score: Float) {
        self.surface = surface
        self.reading = reading
        self.annotation = annotation
        self.source = source
        self.score = score
    }
}

/// Mirror of the `Status` response payload.
public struct EngineStatus: Equatable, Sendable {
    public var project: String?
    public var layers: [String]
    public var entries: UInt64
    public var indexVersion: UInt64
    public var learningAllowed: Bool

    public init(project: String?, layers: [String], entries: UInt64, indexVersion: UInt64, learningAllowed: Bool) {
        self.project = project
        self.layers = layers
        self.entries = entries
        self.indexVersion = indexVersion
        self.learningAllowed = learningAllowed
    }
}

/// Requests sent by the macOS front-end (`#[serde(tag = "type", rename_all = "snake_case")]`).
public enum EngineRequest: Equatable, Sendable, Encodable {
    case hello(client: String, protocolVersion: UInt32)
    case setContext(app: String?, sensitivity: InputSensitivity, pathHint: String?)
    case lookup(reading: String, mode: LookupMode, limit: UInt32)
    case commit(reading: String, surface: String)
    case reset
    case reload
    case status

    private enum Keys: String, CodingKey {
        case type, client, app, sensitivity, reading, mode, limit, surface
        case protocolVersion = "protocol_version"
        case pathHint = "path_hint"
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: Keys.self)
        switch self {
        case let .hello(client, version):
            try c.encode("hello", forKey: .type)
            try c.encode(client, forKey: .client)
            try c.encode(version, forKey: .protocolVersion)
        case let .setContext(app, sensitivity, pathHint):
            try c.encode("set_context", forKey: .type)
            // serde serialises `Option::None` as `null` here (no skip attribute).
            try c.encode(app, forKey: .app)
            try c.encode(sensitivity, forKey: .sensitivity)
            try c.encode(pathHint, forKey: .pathHint)
        case let .lookup(reading, mode, limit):
            try c.encode("lookup", forKey: .type)
            try c.encode(reading, forKey: .reading)
            try c.encode(mode, forKey: .mode)
            try c.encode(limit, forKey: .limit)
        case let .commit(reading, surface):
            try c.encode("commit", forKey: .type)
            try c.encode(reading, forKey: .reading)
            try c.encode(surface, forKey: .surface)
        case .reset:
            try c.encode("reset", forKey: .type)
        case .reload:
            try c.encode("reload", forKey: .type)
        case .status:
            try c.encode("status", forKey: .type)
        }
    }

    /// Value of the `type` tag, for diagnostics.
    public var typeName: String {
        switch self {
        case .hello: "hello"
        case .setContext: "set_context"
        case .lookup: "lookup"
        case .commit: "commit"
        case .reset: "reset"
        case .reload: "reload"
        case .status: "status"
        }
    }
}

/// Responses from the engine.
public enum EngineResponse: Equatable, Sendable, Decodable {
    case hello(server: String, protocolVersion: UInt32)
    case ok
    case candidates([CandidateDTO])
    case status(EngineStatus)
    case error(code: EngineErrorCode, message: String)
    /// Engine-side composition (Windows front-end only). Never requested by macOS.
    case composition

    private enum Keys: String, CodingKey {
        case type, server, candidates, project, layers, entries, code, message
        case protocolVersion = "protocol_version"
        case indexVersion = "index_version"
        case learningAllowed = "learning_allowed"
    }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let type = try c.decode(String.self, forKey: .type)
        switch type {
        case "hello":
            self = .hello(server: try c.decode(String.self, forKey: .server),
                          protocolVersion: try c.decode(UInt32.self, forKey: .protocolVersion))
        case "ok":
            self = .ok
        case "candidates":
            self = .candidates(try c.decode([CandidateDTO].self, forKey: .candidates))
        case "status":
            self = .status(EngineStatus(
                project: try c.decodeIfPresent(String.self, forKey: .project),
                layers: try c.decode([String].self, forKey: .layers),
                entries: try c.decode(UInt64.self, forKey: .entries),
                indexVersion: try c.decode(UInt64.self, forKey: .indexVersion),
                learningAllowed: try c.decode(Bool.self, forKey: .learningAllowed)))
        case "error":
            self = .error(code: try c.decode(EngineErrorCode.self, forKey: .code),
                          message: try c.decode(String.self, forKey: .message))
        case "composition":
            self = .composition
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .type, in: c, debugDescription: "unknown response type \(type)")
        }
    }

    /// Value of the `type` tag, for diagnostics.
    public var typeName: String {
        switch self {
        case .hello: "hello"
        case .ok: "ok"
        case .candidates: "candidates"
        case .status: "status"
        case .error: "error"
        case .composition: "composition"
        }
    }
}

public enum WireError: Error, Equatable, Sendable {
    case tooLarge(Int)
    case malformed(String)
}

/// JSON encoding/decoding of wire messages.
public enum WireCodec {
    public static func encode(_ request: EngineRequest) throws -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        let data: Data
        do {
            data = try encoder.encode(request)
        } catch {
            throw WireError.malformed(String(describing: error))
        }
        guard data.count <= WireProtocol.maxMessageBytes else { throw WireError.tooLarge(data.count) }
        guard let json = String(data: data, encoding: .utf8) else {
            throw WireError.malformed("encoder produced non UTF-8 output")
        }
        return json
    }

    public static func decodeResponse(_ json: String) throws -> EngineResponse {
        let data = Data(json.utf8)
        guard data.count <= WireProtocol.maxMessageBytes else { throw WireError.tooLarge(data.count) }
        do {
            return try JSONDecoder().decode(EngineResponse.self, from: data)
        } catch {
            throw WireError.malformed(String(describing: error))
        }
    }
}
