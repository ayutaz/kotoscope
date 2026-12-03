//! Part-of-speech mapping from [`TermKind`] to each IME's 品詞名, and the lists of
//! part-of-speech names each format accepts.

use crate::ExportFormat;
use kotoscope_core::TermKind;

/// Mozc `user_pos.def` (first column), i.e. Mozc's own part-of-speech names.
pub(crate) const MOZC_USER_POS: &[&str] = &[
    "品詞なし",
    "名詞",
    "短縮よみ",
    "サジェストのみ",
    "固有名詞",
    "人名",
    "姓",
    "名",
    "組織",
    "地名",
    "名詞サ変",
    "名詞形動",
    "数",
    "アルファベット",
    "記号",
    "顔文字",
    "副詞",
    "連体詞",
    "接続詞",
    "感動詞",
    "接頭語",
    "助数詞",
    "接尾一般",
    "接尾人名",
    "接尾地名",
    "動詞ワ行五段",
    "動詞カ行五段",
    "動詞サ行五段",
    "動詞タ行五段",
    "動詞ナ行五段",
    "動詞マ行五段",
    "動詞ラ行五段",
    "動詞ガ行五段",
    "動詞バ行五段",
    "動詞ハ行四段",
    "動詞一段",
    "動詞カ変",
    "動詞サ変",
    "動詞ザ変",
    "動詞ラ変",
    "形容詞",
    "終助詞",
    "句読点",
    "独立語",
    "抑制単語",
];

/// Entries of Mozc `third_party_pos_map.def` that were confirmed in the research
/// document (MS-IME, ATOK and Kotoeri noun-like names). Mozc accepts these in any
/// file type because it looks them up in one merged table.
pub(crate) const MOZC_THIRD_PARTY_POS: &[&str] = &[
    // Microsoft IME
    "地名その他",
    "さ変名詞",
    "形容動詞",
    "形動名詞",
    // ATOK
    "固有人姓",
    "固有人名",
    "固有人他",
    "固有地名",
    "固有組織",
    "固有商品",
    "固有一般",
    // Kotoeri
    "普通名詞",
    "その他の固有名詞",
    "サ変名詞",
];

/// Microsoft IME part-of-speech names (Mozc `third_party_pos_map.def` MS-IME section,
/// noun-like subset). `組織` is deliberately absent (unconfirmed).
pub(crate) const MSIME_POS: &[&str] = &[
    "名詞",
    "固有名詞",
    "人名",
    "姓",
    "名",
    "地名その他",
    "短縮よみ",
    "顔文字",
    "さ変名詞",
    "形容動詞",
    "形動名詞",
];

/// ATOK part-of-speech names (JustSystems FAQ 055196, noun-like subset).
pub(crate) const ATOK_POS: &[&str] = &[
    "名詞",
    "固有人姓",
    "固有人名",
    "固有人他",
    "固有地名",
    "固有組織",
    "固有商品",
    "固有一般",
    "名詞サ変",
    "名詞形動",
];

/// macOS 追加辞書 part-of-speech names (Apple guide, Japanese labels).
pub(crate) const MACOS_TEXT_POS: &[&str] = &[
    "普通名詞",
    "サ変名詞",
    "人名",
    "地名",
    "形容詞",
    "副詞",
    "接尾語",
    "動詞",
    "その他すべての品詞",
];

/// The part-of-speech name written for `kind` in `format`.
///
/// | KotoScope | Mozc / Google | Microsoft IME | ATOK | macOS 追加辞書 |
/// |---|---|---|---|---|
/// | Person | 人名 | 人名 | 固有人他 | 人名 |
/// | Organization | 組織 | 固有名詞 | 固有組織 | 普通名詞 |
/// | Product, Brand | 固有名詞 | 固有名詞 | 固有商品 | 普通名詞 |
/// | Library, Project | 固有名詞 | 固有名詞 | 固有一般 | 普通名詞 |
/// | others | 名詞 | 名詞 | 名詞 | 普通名詞 |
///
/// Returns `""` for [`ExportFormat::MacosUserDictionaryPlist`] (the plist has no
/// part-of-speech field) and [`TermKind::as_str`] for the generic formats.
pub fn pos_for(kind: TermKind, format: ExportFormat) -> &'static str {
    use TermKind::*;
    match format {
        ExportFormat::Mozc | ExportFormat::GoogleJapaneseInput => match kind {
            Person => "人名",
            Organization => "組織",
            Library | Product | Brand | Project => "固有名詞",
            _ => "名詞",
        },
        ExportFormat::MicrosoftIme => match kind {
            Person => "人名",
            // `組織` is not confirmed for the Microsoft IME word list; 固有名詞 is.
            Organization | Library | Product | Brand | Project => "固有名詞",
            _ => "名詞",
        },
        ExportFormat::Atok => match kind {
            // ATOK's 固有人名 means a given name; full names are 固有人他.
            Person => "固有人他",
            Organization => "固有組織",
            Product | Brand => "固有商品",
            Library | Project => "固有一般",
            _ => "名詞",
        },
        ExportFormat::MacosTextDictionary => match kind {
            Person => "人名",
            _ => "普通名詞",
        },
        ExportFormat::MacosUserDictionaryPlist => "",
        ExportFormat::Csv | ExportFormat::Json | ExportFormat::Jsonl => kind.as_str(),
    }
}

/// Part-of-speech names that [`crate::validate`] accepts for `format`.
///
/// For Mozc / Google this is `user_pos.def` plus the confirmed part of
/// `third_party_pos_map.def`; names outside these lists are rejected (safe side).
/// Empty for formats without a part-of-speech column.
pub fn accepted_pos(format: ExportFormat) -> Vec<&'static str> {
    match format {
        ExportFormat::Mozc | ExportFormat::GoogleJapaneseInput => MOZC_USER_POS
            .iter()
            .chain(MOZC_THIRD_PARTY_POS)
            .copied()
            .collect(),
        ExportFormat::MicrosoftIme => MSIME_POS.to_vec(),
        ExportFormat::Atok => ATOK_POS.to_vec(),
        ExportFormat::MacosTextDictionary => MACOS_TEXT_POS.to_vec(),
        ExportFormat::MacosUserDictionaryPlist
        | ExportFormat::Csv
        | ExportFormat::Json
        | ExportFormat::Jsonl => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mapped_pos_is_accepted_by_its_format() {
        for f in ExportFormat::all() {
            let accepted = accepted_pos(*f);
            for k in TermKind::ALL {
                let pos = pos_for(k, *f);
                if f.is_ime_format() && *f != ExportFormat::MacosUserDictionaryPlist {
                    assert!(accepted.contains(&pos), "{f}: {pos}");
                }
            }
        }
        // Mozc can read the MS-IME and ATOK names we emit (single merged table).
        let mozc = accepted_pos(ExportFormat::Mozc);
        for f in [ExportFormat::MicrosoftIme, ExportFormat::Atok] {
            for k in TermKind::ALL {
                assert!(mozc.contains(&pos_for(k, f)), "{f} {k:?}");
            }
        }
    }
}
