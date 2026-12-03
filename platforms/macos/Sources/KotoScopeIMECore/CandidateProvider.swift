/// Source of KotoScope (context dictionary) candidates.
public protocol KotoScopeCandidateProvider: AnyObject {
    /// The focused application / field changed.
    func setContext(app: String?, sensitivity: InputSensitivity) throws
    /// Dictionary lookup. `prefix == false` → exact reading match, `true` → reading prefix (completion).
    func lookup(reading: String, prefix: Bool, limit: Int) throws -> [KotoScopeCandidate]
    /// The user committed `surface` for `reading` (learning, only if the context allows it).
    func commit(reading: String, surface: String) throws
}

/// Carries one JSON request to the engine and returns the JSON response.
/// macOS: the C ABI (`ks_engine_call`). Tests: a recording transport.
public protocol EngineTransport: AnyObject {
    func call(_ requestJSON: String) throws -> String
}

public enum EngineTransportError: Error, Equatable, Sendable {
    /// `ks_engine_new` returned NULL.
    case engineUnavailable(String)
    /// `ks_engine_call` returned NULL.
    case nullResponse
    /// The response was not valid UTF-8.
    case invalidUTF8
}

public enum CandidateProviderError: Error, Equatable, Sendable {
    case protocolVersionMismatch(expected: UInt32, actual: UInt32)
    case engine(code: EngineErrorCode, message: String)
    case unexpectedResponse(String)
}

/// `KotoScopeCandidateProvider` speaking `kotoscope-protocol` JSON over any `EngineTransport`.
public final class ProtocolCandidateProvider<Transport: EngineTransport>: KotoScopeCandidateProvider {
    public let transport: Transport
    public private(set) var serverName: String
    /// Last sensitivity sent with `setContext`. Learning requests are not even sent unless it is
    /// `.normal` (the Rust engine enforces the same rule; this is defence in depth).
    public private(set) var sensitivity: InputSensitivity = .unknown

    /// Performs the `hello` handshake and checks the protocol version.
    public init(transport: Transport, clientName: String) throws {
        self.transport = transport
        self.serverName = ""
        let response = try Self.send(.hello(client: clientName, protocolVersion: WireProtocol.version), via: transport)
        guard case let .hello(server, version) = response else {
            throw CandidateProviderError.unexpectedResponse(response.typeName)
        }
        guard version == WireProtocol.version else {
            throw CandidateProviderError.protocolVersionMismatch(expected: WireProtocol.version, actual: version)
        }
        serverName = server
    }

    private static func send(_ request: EngineRequest, via transport: Transport) throws -> EngineResponse {
        let response = try WireCodec.decodeResponse(try transport.call(try WireCodec.encode(request)))
        if case let .error(code, message) = response {
            throw CandidateProviderError.engine(code: code, message: message)
        }
        return response
    }

    private func expectOK(_ request: EngineRequest) throws {
        let response = try Self.send(request, via: transport)
        guard response == .ok else { throw CandidateProviderError.unexpectedResponse(response.typeName) }
    }

    public func setContext(app: String?, sensitivity: InputSensitivity) throws {
        // Fail safe: until the engine acknowledged the new context, do not learn.
        self.sensitivity = .unknown
        try expectOK(.setContext(app: app, sensitivity: sensitivity, pathHint: nil))
        self.sensitivity = sensitivity
    }

    public func lookup(reading: String, prefix: Bool, limit: Int) throws -> [KotoScopeCandidate] {
        let request = EngineRequest.lookup(
            reading: reading, mode: prefix ? .prefix : .exact, limit: UInt32(clamping: max(0, limit)))
        let response = try Self.send(request, via: transport)
        guard case let .candidates(list) = response else {
            throw CandidateProviderError.unexpectedResponse(response.typeName)
        }
        return list.map(KotoScopeCandidate.init(dto:))
    }

    public func commit(reading: String, surface: String) throws {
        guard sensitivity.allowsLearning else { return }
        try expectOK(.commit(reading: reading, surface: surface))
    }

    public func status() throws -> EngineStatus {
        let response = try Self.send(.status, via: transport)
        guard case let .status(s) = response else { throw CandidateProviderError.unexpectedResponse(response.typeName) }
        return s
    }
}
