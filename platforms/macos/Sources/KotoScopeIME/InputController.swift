import Cocoa
import InputMethodKit
import KotoScopeIMECore

/// One instance per client input session (created by IMKServer). The composition state lives in
/// the shared `CompositionSession`; this class only translates between IMK and the session.
///
/// The ObjC name must match `InputMethodServerControllerClass` in Info.plist.
@objc(KotoScopeInputController)
final class InputController: IMKInputController {
    /// TISInputSourceID of each mode (Info.plist ComponentInputModeDict).
    static func inputSourceID(_ mode: InputMode) -> String {
        "\(AppEnvironment.bundleIdentifier).\(mode == .japanese ? "Japanese" : "Roman")"
    }

    private var env: AppEnvironment { AppEnvironment.shared }
    private var tracker = MarkedTextTracker()
    private var lastSecureInput: Bool?
    private var lastClientBundleID: String?
    private var lastMode: InputMode?

    // MARK: Lifecycle

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        tracker = MarkedTextTracker()
        // Do not query client geometry here: Chromium apps can deadlock on
        // `attributes(forCharacterIndex:)` during activation (azooKey-Desktop note).
        env.panel.hide()
        refreshContext(client: sender as? IMKTextInput, force: true)
    }

    override func deactivateServer(_ sender: Any!) {
        if let session = env.session {
            if let client = sender as? IMKTextInput {
                apply(session.commitAll(), to: client)
            } else {
                session.cancel()
            }
            session.flushLearning()
        }
        env.panel.hide()
        super.deactivateServer(sender)
    }

    override func recognizedEvents(_ sender: Any!) -> Int {
        Int(NSEvent.EventTypeMask.keyDown.rawValue)
    }

    // MARK: Keys

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event, event.type == .keyDown, let client = sender as? IMKTextInput, let session = env.session else {
            return false
        }
        refreshContext(client: client, force: false)
        let raw = RawKeyEvent(keyCode: event.keyCode, characters: event.characters,
                              charactersIgnoringModifiers: event.charactersIgnoringModifiers,
                              modifiers: Self.modifiers(event.modifierFlags))
        let output = session.handle(KeyMapper.map(raw), modifiers: raw.modifiers)
        apply(output, to: client)
        return output.consumed
    }

    override func commitComposition(_ sender: Any!) {
        guard let session = env.session, session.phase != .idle, let client = sender as? IMKTextInput else { return }
        apply(session.commitAll(), to: client)
    }

    /// Mode selected from the input menu / shortcut (value = mode key of ComponentInputModeDict).
    override func setValue(_ value: Any!, forTag tag: Int, client sender: Any!) {
        defer { super.setValue(value, forTag: tag, client: sender) }
        guard let modeID = value as? String, let session = env.session else { return }
        let mode: InputMode = (modeID == "com.apple.inputmethod.Roman" || modeID.hasSuffix(".Roman")) ? .roman : .japanese
        lastMode = mode
        let output = session.setMode(mode)
        if let client = sender as? IMKTextInput { apply(output, to: client, syncMode: false) }
    }

    // MARK: Menu

    override func menu() -> NSMenu! {
        let menu = NSMenu(title: "KotoScope")
        menu.addItem(withTitle: "KotoScope \(AppEnvironment.version)", action: nil, keyEquivalent: "")
        menu.addItem(withTitle: env.engineStatus, action: nil, keyEquivalent: "")
        menu.addItem(withTitle: env.kotoscopeStatus, action: nil, keyEquivalent: "")
        menu.addItem(.separator())
        let live = NSMenuItem(title: "ライブ変換", action: #selector(toggleLiveConversion(_:)), keyEquivalent: "")
        live.state = (env.session?.configuration.liveConversion ?? false) ? .on : .off
        menu.addItem(live)
        return menu
    }

    @objc func toggleLiveConversion(_ sender: Any?) {
        guard let session = env.session else { return }
        session.configuration.liveConversion.toggle()
        UserDefaults.standard.set(session.configuration.liveConversion, forKey: "liveConversion")
    }

    // MARK: Context

    /// Re-evaluate the input context. A full secure-input probe (IORegistry) runs on activation,
    /// on client change and when `IsSecureEventInputEnabled()` flips; otherwise it is skipped.
    private func refreshContext(client: IMKTextInput?, force: Bool) {
        guard let session = env.session else { return }
        let bundleID = client?.bundleIdentifier()
        let secure = SecureInputProbe.isEnabled
        guard force || secure != lastSecureInput || bundleID != lastClientBundleID else { return }
        lastSecureInput = secure
        lastClientBundleID = bundleID
        let decision = env.guardian.evaluate(SecureInputProbe.snapshot(clientBundleID: bundleID))
        if decision.reason != .normal {
            env.log.info("input context: \(String(describing: decision.reason), privacy: .public) app=\(bundleID ?? "nil", privacy: .public)")
        }
        session.updateContext(decision)
    }

    // MARK: Output

    private func apply(_ output: SessionOutput, to client: IMKTextInput, syncMode: Bool = true) {
        // A key passed through without changes must not touch the client's marked text.
        guard output.consumed || output.commitText != nil else { return }
        let notFound = NSRange(location: NSNotFound, length: 0)
        if let text = output.commitText, !text.isEmpty {
            client.insertText(text, replacementRange: notFound)
            tracker.didInsertText()
        }
        let layout = MarkedTextLayout(segments: output.marked, caret: output.caret)
        if tracker.shouldSend(markedTextIsEmpty: layout.text.isEmpty) {
            let attributed = NSMutableAttributedString(string: layout.text)
            for part in layout.parts {
                attributed.setAttributes(attributes(for: part.style),
                                         range: NSRange(location: part.location, length: part.length))
            }
            client.setMarkedText(attributed, selectionRange: NSRange(location: layout.caretUTF16, length: 0),
                                 replacementRange: notFound)
            tracker.didSend(markedTextIsEmpty: layout.text.isEmpty)
        }
        if let list = output.candidates {
            env.panel.onSelect = { [weak self, weak client] index in
                guard let self, let client, let session = self.env.session else { return }
                self.apply(session.selectCandidate(at: index), to: client)
            }
            env.panel.show(list, caretRect: caretRect(client))
        } else {
            env.panel.hide()
        }
        if syncMode, output.mode != lastMode {
            lastMode = output.mode
            client.selectMode(Self.inputSourceID(output.mode))
        }
    }

    private func attributes(for style: MarkedSegment.Style) -> [NSAttributedString.Key: Any] {
        let tsmStyle: Int
        switch style {
        case .input: return [:]  // the client draws its default underline
        case .focused: tsmStyle = kTSMHiliteSelectedConvertedText
        case .unfocused: tsmStyle = kTSMHiliteConvertedText
        }
        let raw = mark(forStyle: tsmStyle, at: NSRange(location: NSNotFound, length: 0)) ?? [:]
        var result: [NSAttributedString.Key: Any] = [:]
        for (key, value) in raw {
            if let k = key as? NSAttributedString.Key {
                result[k] = value
            } else if let k = key as? String {
                result[NSAttributedString.Key(k)] = value
            }
        }
        return result
    }

    private func caretRect(_ client: IMKTextInput) -> NSRect {
        var rect = NSRect.zero
        _ = client.attributes(forCharacterIndex: 0, lineHeightRectangle: &rect)
        return rect
    }

    private static func modifiers(_ flags: NSEvent.ModifierFlags) -> KeyModifiers {
        var m: KeyModifiers = []
        if flags.contains(.shift) { m.insert(.shift) }
        if flags.contains(.control) { m.insert(.control) }
        if flags.contains(.option) { m.insert(.option) }
        if flags.contains(.command) { m.insert(.command) }
        return m
    }
}
