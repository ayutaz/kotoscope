/// Marked text laid out in UTF-16 units (what `IMKTextInput.setMarkedText` expects).
public struct MarkedTextLayout: Equatable, Sendable {
    public struct Part: Equatable, Sendable {
        public var location: Int
        public var length: Int
        public var style: MarkedSegment.Style
    }

    public var text: String
    public var parts: [Part]
    public var caretUTF16: Int

    /// - Parameter caret: caret position in `Character`s (as in `SessionOutput.caret`).
    public init(segments: [MarkedSegment], caret: Int) {
        var text = ""
        var parts: [Part] = []
        for segment in segments where !segment.text.isEmpty {
            let location = text.utf16.count
            text += segment.text
            parts.append(Part(location: location, length: segment.text.utf16.count, style: segment.style))
        }
        self.text = text
        self.parts = parts
        let clamped = min(max(0, caret), text.count)
        caretUTF16 = String(text.prefix(clamped)).utf16.count
    }
}

/// Tracks whether the client currently shows marked text, so that an empty `setMarkedText` is only
/// sent when there is something to clear. Sending it right after `insertText` leaves a zero-length
/// marked range in some apps (azooKey-Desktop #425: Notes drops characters).
public struct MarkedTextTracker: Sendable {
    public private(set) var clientHasMarkedText = false

    public init() {}

    public func shouldSend(markedTextIsEmpty: Bool) -> Bool {
        !markedTextIsEmpty || clientHasMarkedText
    }

    public mutating func didSend(markedTextIsEmpty: Bool) {
        clientHasMarkedText = !markedTextIsEmpty
    }

    /// `insertText` replaces the marked range in the client.
    public mutating func didInsertText() {
        clientHasMarkedText = false
    }
}
