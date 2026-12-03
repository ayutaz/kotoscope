import Testing
@testable import KotoScopeIMECore

@Suite("InputContextGuard")
struct InputContextGuardTests {
    let guardian = InputContextGuard()

    func snapshot(client: String?, secure: Bool, owners: [String]?) -> InputContextSnapshot {
        InputContextSnapshot(clientBundleID: client, secureInputEnabled: secure, secureInputOwnerBundleIDs: owners)
    }

    @Test func normalFieldAllowsLearning() {
        let d = guardian.evaluate(snapshot(client: "com.apple.TextEdit", secure: false, owners: []))
        #expect(d.sensitivity == .normal)
        #expect(d.allowsLearning)
        #expect(d.allowsContextCapture)
        #expect(!d.passthrough)
        #expect(d.reason == .normal)
    }

    @Test func secureInputOwnedByClientIsAPasswordField() {
        let d = guardian.evaluate(snapshot(client: "com.apple.Safari", secure: true, owners: ["com.apple.Safari"]))
        #expect(d.sensitivity == .sensitive)
        #expect(d.passthrough)
        #expect(!d.allowsLearning)
        #expect(d.reason == .secureInputByClient)
    }

    @Test func secureInputHeldByAnotherAppIsIgnoredLikeFcitx5() {
        // 解除し忘れたアプリが secure input を握ったままでも、無関係のアプリの入力は止めない。
        let d = guardian.evaluate(snapshot(client: "com.apple.TextEdit", secure: true, owners: ["com.example.Leaky"]))
        #expect(d.sensitivity == .normal)
        #expect(!d.passthrough)
        #expect(d.reason == .secureInputHeldByOtherApp)
    }

    @Test func secureInputWithUnknownOwnerFailsSafe() {
        for owners in [nil, [] as [String]?] {
            let d = guardian.evaluate(snapshot(client: "com.apple.TextEdit", secure: true, owners: owners))
            #expect(d.sensitivity == .unknown)
            #expect(!d.allowsLearning)
            #expect(!d.allowsContextCapture)
            #expect(!d.passthrough)
            #expect(d.reason == .secureInputOwnerUnknown)
        }
    }

    @Test func unknownClientFailsSafe() {
        let d = guardian.evaluate(snapshot(client: nil, secure: false, owners: []))
        #expect(d.sensitivity == .unknown)
        #expect(!d.allowsLearning)
        #expect(d.reason == .clientUnknown)
        let empty = guardian.evaluate(snapshot(client: "", secure: false, owners: []))
        #expect(empty.sensitivity == .unknown)
    }

    @Test func unknownClientWithSecureInputIsStillUnknownNotPassthrough() {
        let d = guardian.evaluate(snapshot(client: nil, secure: true, owners: ["com.apple.Safari"]))
        #expect(d.sensitivity == .unknown)
        #expect(!d.allowsLearning)
    }

    @Test func passwordOnlyAppsAreAlwaysPassthrough() {
        for app in ["com.apple.loginwindow", "com.apple.SecurityAgent", "com.apple.LocalAuthenticationRemoteService"] {
            let d = guardian.evaluate(snapshot(client: app, secure: false, owners: []))
            #expect(d.sensitivity == .sensitive, "\(app)")
            #expect(d.passthrough)
            #expect(d.reason == .passwordOnlyApp)
        }
    }

    @Test func excludedAppsDisableLearningButKeepConversion() {
        let g = InputContextGuard(learningExcludedApps: ["com.1password.1password"])
        let d = g.evaluate(snapshot(client: "com.1password.1password", secure: false, owners: []))
        #expect(d.sensitivity == .sensitive)
        #expect(!d.passthrough)
        #expect(!d.allowsLearning)
        #expect(d.reason == .learningExcludedApp)
    }
}
