import Foundation

/// Width / script conversions used by F6–F10 and by candidate normalisation.
public enum KanaTransform {
    public static func hiragana(_ s: String) -> String {
        s.applyingTransform(.hiraganaToKatakana, reverse: true) ?? s
    }

    public static func katakana(_ s: String) -> String {
        s.applyingTransform(.hiraganaToKatakana, reverse: false) ?? s
    }

    public static func halfWidthKatakana(_ s: String) -> String {
        katakana(s).applyingTransform(.fullwidthToHalfwidth, reverse: false) ?? s
    }

    public static func fullWidthRoman(_ s: String) -> String {
        s.applyingTransform(.fullwidthToHalfwidth, reverse: true) ?? s
    }

    public static func halfWidthRoman(_ s: String) -> String {
        s.applyingTransform(.fullwidthToHalfwidth, reverse: false) ?? s
    }

    /// F6: ひらがな, F7: 全角カタカナ, F8: 半角カタカナ, F9: 全角英数, F10: 半角英数.
    /// F9/F10 use the raw typed keys (romaji), like macOS / MS-IME.
    public static func apply(functionKey: Int, reading: String, raw: String) -> String? {
        switch functionKey {
        case 6: hiragana(reading)
        case 7: katakana(reading)
        case 8: halfWidthKatakana(reading)
        case 9: fullWidthRoman(halfWidthRoman(raw))
        case 10: halfWidthRoman(raw)
        default: nil
        }
    }

    /// True if `text` is just the reading itself (hiragana or katakana), i.e. no conversion happened.
    public static func isUnconverted(_ text: String, reading: String) -> Bool {
        let r = hiragana(reading)
        return text == r || text == katakana(r)
    }
}
