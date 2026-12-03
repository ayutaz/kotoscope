/// Logical key after mapping a platform key event (cf. `kotoscope_protocol::Key`).
public enum IMEKey: Equatable, Hashable, Sendable {
    /// Printable text produced by the keyboard layout (e.g. "k", "A", "-", "1").
    case character(String)
    case space, enter, backspace, delete, escape, tab
    case left, right, up, down, home, end, pageUp, pageDown
    /// F6...F10.
    case function(Int)
    /// JIS 英数 key.
    case eisu
    /// JIS かな key.
    case kana
    /// Anything else (shortcuts, other function keys). The session decides whether to pass it on.
    case unknown
}

public struct KeyModifiers: OptionSet, Hashable, Sendable {
    public let rawValue: Int
    public init(rawValue: Int) { self.rawValue = rawValue }

    public static let shift = KeyModifiers(rawValue: 1 << 0)
    public static let control = KeyModifiers(rawValue: 1 << 1)
    public static let option = KeyModifiers(rawValue: 1 << 2)
    public static let command = KeyModifiers(rawValue: 1 << 3)
}

/// The parts of an `NSEvent` (key down) the mapper needs. Kept AppKit-free for testing.
public struct RawKeyEvent: Equatable, Sendable {
    public var keyCode: UInt16
    public var characters: String?
    public var charactersIgnoringModifiers: String?
    public var modifiers: KeyModifiers

    public init(keyCode: UInt16, characters: String?, charactersIgnoringModifiers: String?, modifiers: KeyModifiers) {
        self.keyCode = keyCode
        self.characters = characters
        self.charactersIgnoringModifiers = charactersIgnoringModifiers
        self.modifiers = modifiers
    }
}

/// NSEvent keyCode (Carbon `kVK_*`, layout independent) → `IMEKey`.
public enum KeyMapper {
    /// Virtual key codes from HIToolbox/Events.h.
    public enum VK {
        public static let returnKey: UInt16 = 0x24
        public static let tab: UInt16 = 0x30
        public static let space: UInt16 = 0x31
        public static let delete: UInt16 = 0x33  // Backspace
        public static let escape: UInt16 = 0x35
        public static let keypadEnter: UInt16 = 0x4C
        public static let f5: UInt16 = 0x60
        public static let f6: UInt16 = 0x61
        public static let f7: UInt16 = 0x62
        public static let f8: UInt16 = 0x64
        public static let f9: UInt16 = 0x65
        public static let f10: UInt16 = 0x6D
        public static let jisEisu: UInt16 = 0x66
        public static let jisKana: UInt16 = 0x68
        public static let home: UInt16 = 0x73
        public static let pageUp: UInt16 = 0x74
        public static let forwardDelete: UInt16 = 0x75
        public static let end: UInt16 = 0x77
        public static let pageDown: UInt16 = 0x79
        public static let left: UInt16 = 0x7B
        public static let right: UInt16 = 0x7C
        public static let down: UInt16 = 0x7D
        public static let up: UInt16 = 0x7E
        public static let ansiH: UInt16 = 0x04
    }

    public static func map(_ e: RawKeyEvent) -> IMEKey {
        switch e.keyCode {
        case VK.returnKey, VK.keypadEnter: return .enter
        case VK.tab: return .tab
        case VK.space: return .space
        case VK.delete: return .backspace
        case VK.forwardDelete: return .delete
        case VK.escape: return .escape
        case VK.left: return .left
        case VK.right: return .right
        case VK.up: return .up
        case VK.down: return .down
        case VK.home: return .home
        case VK.end: return .end
        case VK.pageUp: return .pageUp
        case VK.pageDown: return .pageDown
        case VK.f6: return .function(6)
        case VK.f7: return .function(7)
        case VK.f8: return .function(8)
        case VK.f9: return .function(9)
        case VK.f10: return .function(10)
        case VK.jisEisu: return .eisu
        case VK.jisKana: return .kana
        default: break
        }
        // Emacs-style Ctrl+H = Backspace (Cocoa text system convention).
        if e.modifiers.contains(.control), !e.modifiers.contains(.command),
           e.charactersIgnoringModifiers?.lowercased() == "h" {
            return .backspace
        }
        if e.modifiers.contains(.control) || e.modifiers.contains(.command) {
            return .unknown
        }
        guard let chars = e.characters, !chars.isEmpty else { return .unknown }
        // Control characters and AppKit function-key private-use characters (U+F700...) are not text.
        let isText = chars.unicodeScalars.allSatisfy { s in
            !(s.value < 0x20 || s.value == 0x7F || (0xF700...0xF8FF).contains(s.value))
        }
        return isText ? .character(chars) : .unknown
    }
}
