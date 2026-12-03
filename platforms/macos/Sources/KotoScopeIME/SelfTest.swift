import Foundation
import KotoScopeIMECore

/// `KotoScopeIME --self-test`: checks that the assembled .app can load its bundled AzooKey
/// dictionary and convert, without starting IMKServer or touching input-source settings.
/// Learning data goes to a temporary KOTOSCOPE_HOME that is removed afterwards.
enum SelfTest {
    static func run() -> Int32 {
        let home = FileManager.default.temporaryDirectory
            .appendingPathComponent("kotoscope-selftest-\(UUID().uuidString)", isDirectory: true)
        setenv("KOTOSCOPE_HOME", home.path, 1)
        defer { try? FileManager.default.removeItem(at: home) }

        let env = AppEnvironment.shared
        print(env.engineStatus)
        print(env.kotoscopeStatus)
        guard let session = env.session else {
            print("FAIL: kana-kanji engine not available")
            return 1
        }
        session.updateContext(env.guardian.evaluate(
            InputContextSnapshot(clientBundleID: "dev.kotoscope.selftest", secureInputEnabled: false,
                                 secureInputOwnerBundleIDs: [])))
        for ch in "kanji" { _ = session.handle(.character(String(ch))) }
        let output = session.handle(.space)
        let items = output.candidates?.items.map(\.text) ?? []
        print("kanji → \(items.prefix(5).joined(separator: " / "))")
        session.cancel()
        guard items.contains("漢字") else {
            print("FAIL: 漢字 not among candidates")
            return 1
        }
        print("OK")
        return 0
    }
}
