import Testing
@testable import KotoScopeIMECore

@Suite("KanaTransform")
struct KanaTransformTests {
    @Test func hiraganaAndKatakana() {
        #expect(KanaTransform.hiragana("カンジ") == "かんじ")
        #expect(KanaTransform.katakana("かんじー") == "カンジー")
        #expect(KanaTransform.katakana("ゔぁ") == "ヴァ")
    }

    @Test func halfWidthKatakana() {
        #expect(KanaTransform.halfWidthKatakana("かんじ") == "ｶﾝｼﾞ")
        #expect(KanaTransform.halfWidthKatakana("てすと、") == "ﾃｽﾄ､")
    }

    @Test func romanWidths() {
        #expect(KanaTransform.fullWidthRoman("kanji-1") == "ｋａｎｊｉ－１")
        #expect(KanaTransform.halfWidthRoman("ｋａｎｊｉ") == "kanji")
        #expect(KanaTransform.halfWidthRoman("kanji") == "kanji")
    }

    @Test func applyFunctionKey() {
        #expect(KanaTransform.apply(functionKey: 6, reading: "かんじ", raw: "kanji") == "かんじ")
        #expect(KanaTransform.apply(functionKey: 7, reading: "かんじ", raw: "kanji") == "カンジ")
        #expect(KanaTransform.apply(functionKey: 8, reading: "かんじ", raw: "kanji") == "ｶﾝｼﾞ")
        #expect(KanaTransform.apply(functionKey: 9, reading: "かんじ", raw: "kanji") == "ｋａｎｊｉ")
        #expect(KanaTransform.apply(functionKey: 10, reading: "かんじ", raw: "kanji") == "kanji")
        #expect(KanaTransform.apply(functionKey: 5, reading: "かんじ", raw: "kanji") == nil)
    }

    @Test func isUnconvertedKana() {
        #expect(KanaTransform.isUnconverted("くばねてす", reading: "くばねてす"))
        #expect(KanaTransform.isUnconverted("クバネテス", reading: "くばねてす"))
        #expect(!KanaTransform.isUnconverted("九羽根テス", reading: "くばねてす"))
    }
}
