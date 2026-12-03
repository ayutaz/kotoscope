import Cocoa
import InputMethodKit
import os

// The IME is a background-only app (LSBackgroundOnly). IMKServer reads InputMethodConnectionName
// from Info.plist and registers the connection; IMK then instantiates the class named by
// InputMethodServerControllerClass (`KotoScopeInputController`) for each client session.

let log = Logger(subsystem: "dev.kotoscope.inputmethod.KotoScope", category: "main")

if CommandLine.arguments.contains("--self-test") {
    exit(SelfTest.run())
}

guard let connectionName = Bundle.main.infoDictionary?["InputMethodConnectionName"] as? String,
      let bundleIdentifier = Bundle.main.bundleIdentifier
else {
    log.fault("Info.plist has no InputMethodConnectionName / bundle id. Run the IME from KotoScope.app.")
    exit(1)
}

guard let server = IMKServer(name: connectionName, bundleIdentifier: bundleIdentifier) else {
    log.fault("IMKServer(name: \(connectionName, privacy: .public)) failed")
    exit(1)
}

log.info("KotoScope IME started (\(bundleIdentifier, privacy: .public))")
// Build the converter before the first key arrives.
_ = AppEnvironment.shared
withExtendedLifetime(server) {
    NSApplication.shared.run()
}
