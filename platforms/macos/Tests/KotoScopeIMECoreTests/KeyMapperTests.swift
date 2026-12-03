import Testing
@testable import KotoScopeIMECore

@Suite("KeyMapper")
struct KeyMapperTests {
    func ev(_ code: UInt16, _ chars: String? = nil, ignoring: String? = nil, _ mods: KeyModifiers = []) -> RawKeyEvent {
        RawKeyEvent(keyCode: code, characters: chars, charactersIgnoringModifiers: ignoring ?? chars, modifiers: mods)
    }

    @Test func specialKeysByVirtualKeyCode() {
        #expect(KeyMapper.map(ev(0x24, "\r")) == .enter)
        #expect(KeyMapper.map(ev(0x4C, "\u{3}")) == .enter)  // テンキーの Enter
        #expect(KeyMapper.map(ev(0x31, " ")) == .space)
        #expect(KeyMapper.map(ev(0x33, "\u{7f}")) == .backspace)
        #expect(KeyMapper.map(ev(0x75, "\u{f728}")) == .delete)
        #expect(KeyMapper.map(ev(0x35, "\u{1b}")) == .escape)
        #expect(KeyMapper.map(ev(0x30, "\t")) == .tab)
        #expect(KeyMapper.map(ev(0x7B)) == .left)
        #expect(KeyMapper.map(ev(0x7C)) == .right)
        #expect(KeyMapper.map(ev(0x7D)) == .down)
        #expect(KeyMapper.map(ev(0x7E)) == .up)
        #expect(KeyMapper.map(ev(0x73)) == .home)
        #expect(KeyMapper.map(ev(0x77)) == .end)
        #expect(KeyMapper.map(ev(0x74)) == .pageUp)
        #expect(KeyMapper.map(ev(0x79)) == .pageDown)
    }

    @Test func functionKeysF6toF10() {
        #expect(KeyMapper.map(ev(0x61)) == .function(6))
        #expect(KeyMapper.map(ev(0x62)) == .function(7))
        #expect(KeyMapper.map(ev(0x64)) == .function(8))
        #expect(KeyMapper.map(ev(0x65)) == .function(9))
        #expect(KeyMapper.map(ev(0x6D)) == .function(10))
        #expect(KeyMapper.map(ev(0x60)) == .unknown)  // F5 は扱わない
    }

    @Test func jisEisuAndKanaKeys() {
        #expect(KeyMapper.map(ev(0x66)) == .eisu)
        #expect(KeyMapper.map(ev(0x68)) == .kana)
    }

    @Test func printableCharactersUseLayoutOutput() {
        #expect(KeyMapper.map(ev(0x28, "k")) == .character("k"))
        #expect(KeyMapper.map(ev(0x00, "A", ignoring: "a", .shift)) == .character("A"))
        #expect(KeyMapper.map(ev(0x1B, "-")) == .character("-"))
        #expect(KeyMapper.map(ev(0x12, "1")) == .character("1"))
        // JIS の ¥ キーは \ ではなく ¥ を出す配列もある。配列の出力をそのまま使う。
        #expect(KeyMapper.map(ev(0x5D, "¥")) == .character("¥"))
    }

    @Test func controlHIsBackspace() {
        #expect(KeyMapper.map(ev(0x04, "\u{8}", ignoring: "h", .control)) == .backspace)
    }

    @Test func controlAndCommandCombinationsAreNotTextInput() {
        #expect(KeyMapper.map(ev(0x08, "\u{3}", ignoring: "c", .command)) == .unknown)
        #expect(KeyMapper.map(ev(0x00, "\u{1}", ignoring: "a", .control)) == .unknown)
    }

    @Test func controlCharactersWithoutKnownKeyCodeAreUnknown() {
        #expect(KeyMapper.map(ev(0x7A, "\u{f704}")) == .unknown)  // F1 (Unicode private use)
        #expect(KeyMapper.map(ev(0x50, nil)) == .unknown)
        #expect(KeyMapper.map(ev(0x50, "")) == .unknown)
    }
}
