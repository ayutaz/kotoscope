import Testing
@testable import KotoScopeIMECore

@Suite("MarkedTextLayout")
struct MarkedTextLayoutTests {
    @Test func rangesAndCaretAreInUTF16() {
        // 😀 は UTF-16 で 2 単位
        let layout = MarkedTextLayout(segments: [
            MarkedSegment(text: "😀漢字", style: .focused),
            MarkedSegment(text: "のせってい", style: .unfocused),
        ], caret: 3)
        #expect(layout.text == "😀漢字のせってい")
        #expect(layout.parts.map(\.location) == [0, 4])
        #expect(layout.parts.map(\.length) == [4, 5])
        #expect(layout.parts.map(\.style) == [.focused, .unfocused])
        #expect(layout.caretUTF16 == 4)
    }

    @Test func caretIsClamped() {
        let layout = MarkedTextLayout(segments: [MarkedSegment(text: "かんじ", style: .input)], caret: 10)
        #expect(layout.caretUTF16 == 3)
        #expect(MarkedTextLayout(segments: [], caret: 0).text.isEmpty)
    }

    @Test func emptySegmentsAreSkipped() {
        let layout = MarkedTextLayout(segments: [
            MarkedSegment(text: "", style: .focused), MarkedSegment(text: "あ", style: .unfocused),
        ], caret: 1)
        #expect(layout.parts.count == 1)
        #expect(layout.parts[0].location == 0)
    }
}

@Suite("MarkedTextTracker")
struct MarkedTextTrackerTests {
    @Test func emptyMarkedTextIsOnlySentWhenSomethingIsShown() {
        var t = MarkedTextTracker()
        #expect(!t.shouldSend(markedTextIsEmpty: true))  // 何も出していない
        #expect(t.shouldSend(markedTextIsEmpty: false))
        t.didSend(markedTextIsEmpty: false)
        #expect(t.shouldSend(markedTextIsEmpty: true))   // 消す必要がある
        t.didSend(markedTextIsEmpty: true)
        #expect(!t.shouldSend(markedTextIsEmpty: true))
    }

    @Test func insertTextClearsTheClientMarkedText() {
        var t = MarkedTextTracker()
        t.didSend(markedTextIsEmpty: false)
        t.didInsertText()
        // 確定直後に空の setMarkedText を送ると「メモ」等で長さ 0 の未確定範囲が残る（azooKey-Desktop #425 の対策）
        #expect(!t.shouldSend(markedTextIsEmpty: true))
    }
}
