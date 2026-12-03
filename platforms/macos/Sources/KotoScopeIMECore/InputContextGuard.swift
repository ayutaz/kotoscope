/// What the IME could observe about the focused input field.
public struct InputContextSnapshot: Equatable, Sendable {
    /// `IMKTextInput.bundleIdentifier()` of the client. nil/empty → unknown.
    public var clientBundleID: String?
    /// `IsSecureEventInputEnabled()` (true if *any* process enabled secure input).
    public var secureInputEnabled: Bool
    /// Bundle ids of the processes holding secure input (IORegistry `kCGSSessionSecureInputPID`
    /// → `NSRunningApplication`). nil or empty → could not be determined.
    public var secureInputOwnerBundleIDs: [String]?

    public init(clientBundleID: String?, secureInputEnabled: Bool, secureInputOwnerBundleIDs: [String]?) {
        self.clientBundleID = clientBundleID
        self.secureInputEnabled = secureInputEnabled
        self.secureInputOwnerBundleIDs = secureInputOwnerBundleIDs
    }
}

/// Decision for the current input context.
public struct InputContextDecision: Equatable, Sendable {
    public enum Reason: Equatable, Sendable {
        case normal
        /// Client could not be identified → fail safe (no learning / context capture).
        case clientUnknown
        /// Secure input is on and the client itself enabled it → password field.
        case secureInputByClient
        /// Secure input is on but we could not tell which process enabled it → fail safe.
        case secureInputOwnerUnknown
        /// Secure input is held by an unrelated process (apps that forget DisableSecureEventInput).
        case secureInputHeldByOtherApp
        /// Apps that only have password fields (login window, auth dialogs).
        case passwordOnlyApp
        /// User-configured: convert normally but never learn / capture context.
        case learningExcludedApp
    }

    public var app: String?
    public var sensitivity: InputSensitivity
    /// Do not compose at all: every key goes to the application unchanged (password fields).
    public var passthrough: Bool
    public var reason: Reason

    public var allowsLearning: Bool { sensitivity.allowsLearning }
    public var allowsContextCapture: Bool { sensitivity.allowsContextCapture }
}

/// Decides whether the focused field is safe for learning and context capture.
///
/// Method (docs/research/native-ime-platforms.md §2.7, same as fcitx5-macos): trust secure input
/// only if the process that enabled it is the client itself; when this cannot be determined,
/// fall back to the safe side (`unknown`: convert, but never learn or capture context).
public struct InputContextGuard: Sendable {
    /// Apps that only contain password fields (some never call EnableSecureEventInput).
    public static let passwordOnlyApps: Set<String> = [
        "com.apple.loginwindow",
        "com.apple.SecurityAgent",
        "com.apple.LocalAuthenticationRemoteService",
        "com.apple.wifi.WiFiAgent",
        "com.apple.wifi-settings-extension",
    ]

    public var learningExcludedApps: Set<String>

    public init(learningExcludedApps: Set<String> = []) {
        self.learningExcludedApps = learningExcludedApps
    }

    public func evaluate(_ s: InputContextSnapshot) -> InputContextDecision {
        guard let client = s.clientBundleID, !client.isEmpty else {
            return .init(app: nil, sensitivity: .unknown, passthrough: false, reason: .clientUnknown)
        }
        if Self.passwordOnlyApps.contains(client) {
            return .init(app: client, sensitivity: .sensitive, passthrough: true, reason: .passwordOnlyApp)
        }
        if s.secureInputEnabled {
            guard let owners = s.secureInputOwnerBundleIDs, !owners.isEmpty else {
                return .init(app: client, sensitivity: .unknown, passthrough: false, reason: .secureInputOwnerUnknown)
            }
            if owners.contains(client) {
                return .init(app: client, sensitivity: .sensitive, passthrough: true, reason: .secureInputByClient)
            }
            if learningExcludedApps.contains(client) {
                return .init(app: client, sensitivity: .sensitive, passthrough: false, reason: .learningExcludedApp)
            }
            return .init(app: client, sensitivity: .normal, passthrough: false, reason: .secureInputHeldByOtherApp)
        }
        if learningExcludedApps.contains(client) {
            return .init(app: client, sensitivity: .sensitive, passthrough: false, reason: .learningExcludedApp)
        }
        return .init(app: client, sensitivity: .normal, passthrough: false, reason: .normal)
    }

    /// Decision used before anything is known (fail safe).
    public static let initial = InputContextDecision(
        app: nil, sensitivity: .unknown, passthrough: false, reason: .clientUnknown)
}
