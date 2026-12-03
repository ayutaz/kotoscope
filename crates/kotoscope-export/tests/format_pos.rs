use kotoscope_core::TermKind;
use kotoscope_export::{pos_for, ExportFormat};

#[test]
fn parse_accepts_documented_names() {
    let cases = [
        ("mozc", ExportFormat::Mozc),
        ("google", ExportFormat::GoogleJapaneseInput),
        ("microsoft-ime", ExportFormat::MicrosoftIme),
        ("macos", ExportFormat::MacosUserDictionaryPlist),
        ("macos-text", ExportFormat::MacosTextDictionary),
        ("atok", ExportFormat::Atok),
        ("csv", ExportFormat::Csv),
        ("json", ExportFormat::Json),
        ("jsonl", ExportFormat::Jsonl),
    ];
    for (s, f) in cases {
        assert_eq!(ExportFormat::parse(s), Some(f), "{s}");
        assert_eq!(ExportFormat::parse(&s.to_uppercase()), Some(f), "{s} upper");
    }
    assert_eq!(ExportFormat::parse(" Mozc "), Some(ExportFormat::Mozc));
    assert_eq!(
        ExportFormat::parse("msime"),
        Some(ExportFormat::MicrosoftIme)
    );
    assert_eq!(ExportFormat::parse("kotoeri"), None);
    assert_eq!(ExportFormat::parse(""), None);
}

#[test]
fn name_roundtrips_and_all_is_complete() {
    assert_eq!(ExportFormat::all().len(), 9);
    for f in ExportFormat::all() {
        assert_eq!(ExportFormat::parse(f.name()), Some(*f));
        assert_eq!(f.to_string(), f.name());
    }
}

#[test]
fn file_extensions() {
    use ExportFormat::*;
    assert_eq!(Mozc.file_extension(), "txt");
    assert_eq!(GoogleJapaneseInput.file_extension(), "txt");
    assert_eq!(MicrosoftIme.file_extension(), "txt");
    assert_eq!(MacosUserDictionaryPlist.file_extension(), "plist");
    assert_eq!(MacosTextDictionary.file_extension(), "txt");
    assert_eq!(Atok.file_extension(), "txt");
    assert_eq!(Csv.file_extension(), "csv");
    assert_eq!(Json.file_extension(), "json");
    assert_eq!(Jsonl.file_extension(), "jsonl");
    assert!(Atok.is_ime_format());
    assert!(!Jsonl.is_ime_format());
}

#[test]
fn pos_mapping_follows_the_table() {
    use ExportFormat::*;
    use TermKind::*;
    // Mozc / Google
    for f in [Mozc, GoogleJapaneseInput] {
        assert_eq!(pos_for(Person, f), "人名");
        assert_eq!(pos_for(Organization, f), "組織");
        for k in [Library, Product, Brand, Project] {
            assert_eq!(pos_for(k, f), "固有名詞");
        }
        for k in [TechTerm, Function, BusinessTerm, Abbreviation, Other] {
            assert_eq!(pos_for(k, f), "名詞");
        }
    }
    // Microsoft IME: 組織 is unconfirmed, so 固有名詞.
    assert_eq!(pos_for(Person, MicrosoftIme), "人名");
    assert_eq!(pos_for(Organization, MicrosoftIme), "固有名詞");
    assert_eq!(pos_for(Library, MicrosoftIme), "固有名詞");
    assert_eq!(pos_for(TechTerm, MicrosoftIme), "名詞");
    // ATOK
    assert_eq!(pos_for(Person, Atok), "固有人他");
    assert_eq!(pos_for(Organization, Atok), "固有組織");
    assert_eq!(pos_for(Product, Atok), "固有商品");
    assert_eq!(pos_for(Brand, Atok), "固有商品");
    assert_eq!(pos_for(Library, Atok), "固有一般");
    assert_eq!(pos_for(Project, Atok), "固有一般");
    assert_eq!(pos_for(Command, Atok), "名詞");
    // macOS
    assert_eq!(pos_for(Person, MacosTextDictionary), "人名");
    assert_eq!(pos_for(Organization, MacosTextDictionary), "普通名詞");
    assert_eq!(pos_for(Library, MacosTextDictionary), "普通名詞");
    assert_eq!(pos_for(Person, MacosUserDictionaryPlist), "");
    // generic
    for f in [Csv, Json, Jsonl] {
        for k in TermKind::ALL {
            assert_eq!(pos_for(k, f), k.as_str());
        }
    }
}
