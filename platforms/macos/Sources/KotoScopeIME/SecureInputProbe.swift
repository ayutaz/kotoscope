import AppKit
import Carbon
import IOKit
import KotoScopeIMECore

/// Reads the system's secure-input state. The decision logic lives in `InputContextGuard`.
///
/// Method (docs/research/native-ime-platforms.md §2.7): `IsSecureEventInputEnabled()` tells whether
/// *any* process enabled secure input; the IORegistry root's `IOConsoleUsers[*].kCGSSessionSecureInputPID`
/// tells which one. Its bundle id is compared with the client's.
enum SecureInputProbe {
    static var isEnabled: Bool { IsSecureEventInputEnabled() }

    /// PIDs holding secure input; nil if the IORegistry could not be read.
    static func ownerPIDs() -> [pid_t]? {
        let root = IORegistryGetRootEntry(kIOMainPortDefault)
        guard root != 0 else { return nil }
        defer { IOObjectRelease(root) }
        guard let value = IORegistryEntryCreateCFProperty(root, "IOConsoleUsers" as CFString, kCFAllocatorDefault, 0)?
            .takeRetainedValue(), let users = value as? [[String: Any]]
        else { return nil }
        return users.compactMap { ($0["kCGSSessionSecureInputPID"] as? NSNumber)?.int32Value }.filter { $0 != 0 }
    }

    /// Bundle ids of the secure-input owners; nil if unknown. Processes without a bundle id are
    /// dropped, which may yield an empty list (→ treated as unknown by the guard).
    static func ownerBundleIDs() -> [String]? {
        ownerPIDs()?.compactMap { NSRunningApplication(processIdentifier: $0)?.bundleIdentifier }
    }

    static func snapshot(clientBundleID: String?) -> InputContextSnapshot {
        let enabled = isEnabled
        return InputContextSnapshot(
            clientBundleID: clientBundleID,
            secureInputEnabled: enabled,
            secureInputOwnerBundleIDs: enabled ? ownerBundleIDs() : [])
    }
}
