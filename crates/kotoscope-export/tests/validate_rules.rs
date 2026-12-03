mod common;

use common::*;
use kotoscope_core::ErrorCode;
use kotoscope_export::{guess_ime_type, inspect, validate, ExportFormat, MozcImeType, Severity};

const MOZC_HEADER: &str = "# KotoScope export (Mozc)\n";

fn mozc(body: &str) -> Vec<u8> {
    format!("{MOZC_HEADER}{body}").into_bytes()
}

fn assert_rejects(format: ExportFormat, bytes: &[u8], code: &str) {
    let report = inspect(format, bytes);
    assert!(
        !report.is_valid(),
        "{format}: expected rejection ({code}), got {report:?}"
    );
    assert!(
        report.errors().any(|i| i.code == code),
        "{format}: expected error code {code}, got {:?}",
        report.issues
    );
    let err = validate(format, bytes).unwrap_err();
    assert_eq!(err.code, ErrorCode::Parse);
}

fn assert_accepts(format: ExportFormat, bytes: &[u8]) -> kotoscope_export::ValidationReport {
    let report = validate(format, bytes).unwrap_or_else(|e| panic!("{format}: {e}"));
    assert!(report.is_valid());
    report
}

#[test]
fn guess_ime_type_matches_mozc_importer() {
    // Expectations from Mozc's user_dictionary_importer_test.cc.
    assert_eq!(guess_ime_type("!Microsoft IME"), MozcImeType::MsIme);
    assert_eq!(
        guess_ime_type("!microsoft ime dictionary tool"),
        MozcImeType::MsIme
    );
    assert_eq!(
        guess_ime_type("!!ATOK_TANGO_TEXT_HEADER_1"),
        MozcImeType::Atok
    );
    assert_eq!(
        guess_ime_type("!!atok_tango_text_header_1"),
        MozcImeType::Atok
    );
    assert_eq!(guess_ime_type("!!DICUT10"), MozcImeType::NotSupported);
    assert_eq!(guess_ime_type("!!DICUT11"), MozcImeType::Atok);
    assert_eq!(guess_ime_type("!!DICUT20"), MozcImeType::Atok);
    assert_eq!(guess_ime_type("!!DICUTabc"), MozcImeType::NotSupported);
    assert_eq!(
        guess_ime_type("\"きょうと\",\"京都\",\"地名\""),
        MozcImeType::Kotoeri
    );
    assert_eq!(guess_ime_type("\"a\tb\""), MozcImeType::Mozc);
    assert_eq!(
        guess_ime_type("# Gboard Dictionary version:1"),
        MozcImeType::Gboard
    );
    assert_eq!(guess_ime_type("# comment"), MozcImeType::Mozc);
    assert_eq!(guess_ime_type("よみ\t単語\t名詞"), MozcImeType::Mozc);
    assert_eq!(guess_ime_type("foo"), MozcImeType::NotSupported);
    assert_eq!(guess_ime_type(""), MozcImeType::NotSupported);
}

#[test]
fn mozc_accepts_well_formed_files() {
    let body = "ぽすぐれ\tPostgreSQL\t固有名詞\tDB\n\
                しぶや\t渋谷\t地名その他\n\
                やまだ\t山田\t固有人姓\n\
                あ\tA\t名詞*\n\
                い\tI\t名詞:ja\n\
                う\tU\t名詞\tc\textra\n\
                postgres\tPostgreSQL\t固有名詞\n\
                \n\
                # trailing comment\n";
    let report = assert_accepts(ExportFormat::Mozc, &mozc(body));
    assert_eq!(report.entries, 7);
    // 5th column is ignored by Mozc: warning only.
    assert!(report
        .issues
        .iter()
        .any(|i| i.code == "columns" && i.severity == Severity::Warning));
    // UTF-8 with BOM, CRLF, and UTF-16LE are accepted by Mozc as well.
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend(mozc("あ\tA\t名詞\r\n"));
    assert_eq!(
        assert_accepts(ExportFormat::GoogleJapaneseInput, &bom).entries,
        1
    );
    let utf16 = encode_utf16le_bom(&format!("{MOZC_HEADER}あ\tA\t名詞\n"));
    assert_eq!(assert_accepts(ExportFormat::Mozc, &utf16).entries, 1);
}

#[test]
fn mozc_rejects_broken_files() {
    assert_rejects(ExportFormat::Mozc, b"\xff\xfe\xfd", "encoding");
    assert_rejects(ExportFormat::Mozc, b"# x\n\xe3\x81\n", "encoding");
    assert_rejects(
        ExportFormat::Mozc,
        "# Gboard Dictionary version:1\nあ\tA\tja\n".as_bytes(),
        "gboard",
    );
    assert_rejects(ExportFormat::Mozc, "\nあ\tA\t名詞\n".as_bytes(), "ime_type");
    assert_rejects(
        ExportFormat::Mozc,
        "!Microsoft IME Dictionary Tool\nあ\tA\t名詞\n".as_bytes(),
        "ime_type",
    );
    assert_rejects(ExportFormat::Mozc, &mozc("あ\tA\n"), "columns");
    assert_rejects(ExportFormat::Mozc, &mozc("あ\tA\t動物\n"), "pos");
    assert_rejects(ExportFormat::Mozc, &mozc("あ\tA\t\n"), "pos");
    assert_rejects(ExportFormat::Mozc, &mozc("\tA\t名詞\n"), "empty_field");
    assert_rejects(ExportFormat::Mozc, &mozc("あ\t\t名詞\n"), "empty_field");
    assert_rejects(
        ExportFormat::Mozc,
        &mozc(&format!("{}\tA\t名詞\n", "あ".repeat(101))),
        "length",
    );
    assert_rejects(
        ExportFormat::Mozc,
        &mozc(&format!("あ\t{}\t名詞\n", "字".repeat(101))),
        "length",
    );
    assert_rejects(
        ExportFormat::Mozc,
        &mozc(&format!("あ\tA\t名詞\t{}\n", "x".repeat(301))),
        "length",
    );
    assert_rejects(ExportFormat::Mozc, &mozc("漢字\tA\t名詞\n"), "reading_char");
    assert_rejects(
        ExportFormat::Mozc,
        &mozc("あ い\tA\t名詞\n"),
        "reading_char",
    );
    assert_rejects(
        ExportFormat::Mozc,
        &mozc("#はっしゅ\tハッシュ\t名詞\n"),
        "comment_row",
    );
}

#[test]
fn mozc_reading_normalization_matches_gui_rules() {
    // Katakana, half-width kana and full-width ASCII are normalized before the check.
    let body = "カタカナ\tA\t名詞\nｶﾞｷﾞ\tB\t名詞\nＡＢＣ\tC\t名詞\n「かぎ」〜・\tD\t名詞\n";
    assert_eq!(assert_accepts(ExportFormat::Mozc, &mozc(body)).entries, 4);
}

#[test]
fn mozc_duplicates_and_too_many_rows() {
    let report = assert_accepts(ExportFormat::Mozc, &mozc("あ\tA\t名詞\nあ\tA\t名詞\n"));
    assert!(report
        .issues
        .iter()
        .any(|i| i.code == "duplicate" && i.severity == Severity::Warning));
}

#[test]
fn ms_ime_rejects_broken_files() {
    let header = "!Microsoft IME Dictionary Tool\r\n!Format:WORDLIST\r\n\r\n";
    let ok = encode_utf16le_bom(&format!("{header}やまだ\t山田\t姓\r\n"));
    assert_eq!(assert_accepts(ExportFormat::MicrosoftIme, &ok).entries, 1);

    assert_rejects(
        ExportFormat::MicrosoftIme,
        format!("{header}やまだ\t山田\t姓\r\n").as_bytes(),
        "bom",
    );
    let mut odd = ok.clone();
    odd.push(0x00);
    assert_rejects(ExportFormat::MicrosoftIme, &odd, "encoding");
    let mut lone = vec![0xFF, 0xFE];
    lone.extend_from_slice(&0xD800u16.to_le_bytes());
    assert_rejects(ExportFormat::MicrosoftIme, &lone, "encoding");
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom("やまだ\t山田\t姓\r\n"),
        "header",
    );
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom(&format!("{header}やまだ\t山田\t姓\n")),
        "newline",
    );
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom(&format!("{header}こと\t社\t組織\r\n")),
        "pos",
    );
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom(&format!("{header}ヤマダ\t山田\t姓\r\n")),
        "reading_char",
    );
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom(&format!("{header}やまだ\t山田\r\n")),
        "columns",
    );
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom(&format!("{header}やまだ\t{}\t名詞\r\n", "字".repeat(61))),
        "length",
    );
}

#[test]
fn atok_rejects_broken_files() {
    let header = "!!ATOK_TANGO_TEXT_HEADER_1\r\n!!KotoScope export\r\n";
    let ok = encode_utf16le_bom(&format!(
        "{header}やまだ\t山田\t固有人姓\tコメント\r\nえーぴーあい\tAPI\t名詞\r\n"
    ));
    assert_eq!(assert_accepts(ExportFormat::Atok, &ok).entries, 2);
    let lower = encode_utf16le_bom("!!atok_tango_text_header_1\r\nあいう\tA\t名詞\r\n");
    assert_accepts(ExportFormat::Atok, &lower);

    assert_rejects(
        ExportFormat::Atok,
        &encode_utf16le_bom("!ATOK_TANGO_TEXT_HEADER_1\r\nあ\tA\t名詞\r\n"),
        "header",
    );
    assert_rejects(
        ExportFormat::Atok,
        format!("{header}あ\tA\t名詞\r\n").as_bytes(),
        "bom",
    );
    assert_rejects(
        ExportFormat::Atok,
        &encode_utf16le_bom(&format!("{header}あ\tA\t人名\r\n")),
        "pos",
    );
    assert_rejects(
        ExportFormat::Atok,
        &encode_utf16le_bom(&format!("{header}ーあ\tA\t名詞\r\n")),
        "reading_start",
    );
    assert_rejects(
        ExportFormat::Atok,
        &encode_utf16le_bom(&format!("{header}漢\tA\t名詞\r\n")),
        "reading_char",
    );
    assert_rejects(
        ExportFormat::Atok,
        &encode_utf16le_bom(&format!("{header}{}\tA\t名詞\r\n", "あ".repeat(33))),
        "length",
    );
    assert_rejects(
        ExportFormat::Atok,
        &encode_utf16le_bom(&format!("{header}!あ\tA\t名詞\r\n")),
        "comment_row",
    );
}

#[test]
fn macos_text_rejects_broken_files() {
    let ok = "こーど,\"Code Review, v2\",普通名詞,,\"メモ\"\nやまだ,山田,人名\n";
    assert_eq!(
        assert_accepts(ExportFormat::MacosTextDictionary, ok.as_bytes()).entries,
        2
    );

    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "こーど,Code Review,普通名詞\n".as_bytes(),
        "quote",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "こーど,\"Code\"x,普通名詞\n".as_bytes(),
        "quote",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "こーど,\"Code,普通名詞\n".as_bytes(),
        "quote",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "こーど,Code,普通名詞,メモ\n".as_bytes(),
        "columns",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "こーど,Code,名詞\n".as_bytes(),
        "pos",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "コード,Code,普通名詞\n".as_bytes(),
        "reading_char",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        format!("あ,{},普通名詞,,{}\n", "字".repeat(60), "x".repeat(70)).as_bytes(),
        "length",
    );
    assert_rejects(ExportFormat::MacosTextDictionary, b"\xe3\x81", "encoding");
}

#[test]
fn plist_rejects_broken_files() {
    let head = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n";
    let dict = "<dict><key>phrase</key><string>AT&amp;T</string><key>shortcut</key><string>えーてぃー</string></dict>";
    let ok = format!("{head}<plist version=\"1.0\"><array>{dict}</array></plist>\n");
    assert_eq!(
        assert_accepts(ExportFormat::MacosUserDictionaryPlist, ok.as_bytes()).entries,
        1
    );

    let unescaped = ok.replace("AT&amp;T", "AT&T");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        unescaped.as_bytes(),
        "xml",
    );
    let missing = ok.replace("<key>shortcut</key><string>えーてぃー</string>", "");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        missing.as_bytes(),
        "structure",
    );
    let wrong_root = format!("{head}<dict></dict>\n");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        wrong_root.as_bytes(),
        "structure",
    );
    let sjis = ok.replace("UTF-8", "Shift_JIS");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        sjis.as_bytes(),
        "encoding",
    );
    let katakana = ok.replace("えーてぃー", "エーティー");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        katakana.as_bytes(),
        "reading_char",
    );
    let empty = ok.replace("<string>AT&amp;T</string>", "<string/>");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        empty.as_bytes(),
        "empty_field",
    );
    let truncated = ok.replace("</array></plist>\n", "");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        truncated.as_bytes(),
        "structure",
    );
    let cut = &ok[..ok.len() - 20];
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        cut.as_bytes(),
        "xml",
    );
}

#[test]
fn generic_formats_reject_broken_files() {
    let rec = r#"{"surface":"PostgreSQL","reading":"ぽすぐれ","readings":[{"kana":"ぽすぐれ","source":"lexicon","confidence":0.9}],"kind":"library","layer":"project:demo","weight":0.5,"provenance":[]}"#;
    assert_eq!(
        assert_accepts(ExportFormat::Jsonl, format!("{rec}\n").as_bytes()).entries,
        1
    );
    let doc = format!(r#"{{"format":"kotoscope-export","version":1,"entries":[{rec}]}}"#);
    assert_eq!(
        assert_accepts(ExportFormat::Json, doc.as_bytes()).entries,
        1
    );

    assert_rejects(
        ExportFormat::Json,
        doc.replace("kotoscope-export", "other").as_bytes(),
        "header",
    );
    assert_rejects(
        ExportFormat::Json,
        doc.replace("\"version\":1", "\"version\":2").as_bytes(),
        "header",
    );
    assert_rejects(
        ExportFormat::Json,
        doc.replace("\"weight\"", "\"extra\":1,\"weight\"")
            .as_bytes(),
        "json",
    );
    assert_rejects(ExportFormat::Jsonl, b"{not json}\n", "json");
    assert_rejects(
        ExportFormat::Jsonl,
        rec.replace("\"reading\":\"ぽすぐれ\"", "\"reading\":\"ぽす\"")
            .as_bytes(),
        "reading",
    );
    assert_rejects(
        ExportFormat::Jsonl,
        rec.replace("ぽすぐれ", "ポスグレ").as_bytes(),
        "reading",
    );
    assert_rejects(
        ExportFormat::Jsonl,
        rec.replace("project:demo", "project").as_bytes(),
        "layer",
    );
    assert_rejects(
        ExportFormat::Jsonl,
        rec.replace("project:demo", "nope:x").as_bytes(),
        "layer",
    );
    assert_rejects(
        ExportFormat::Jsonl,
        rec.replace("0.5", "2.0").as_bytes(),
        "weight",
    );
    assert_rejects(
        ExportFormat::Jsonl,
        rec.replace("0.9", "1.5").as_bytes(),
        "reading",
    );
    assert_rejects(
        ExportFormat::Jsonl,
        rec.replace("\"PostgreSQL\"", "\"\"").as_bytes(),
        "surface",
    );
    assert_rejects(
        ExportFormat::Jsonl,
        rec.replace(
            "\"readings\":[{\"kana\":\"ぽすぐれ\",\"source\":\"lexicon\",\"confidence\":0.9}]",
            "\"readings\":[]",
        )
        .as_bytes(),
        "reading",
    );

    let csv_ok = "surface,reading,readings,kind,layer,weight,provenance,comment\r\nPostgreSQL,ぽすぐれ,\"[{\"\"kana\"\":\"\"ぽすぐれ\"\",\"\"source\"\":\"\"lexicon\"\",\"\"confidence\"\":0.9}]\",library,project:demo,0.5,[],\r\n";
    assert_eq!(
        assert_accepts(ExportFormat::Csv, csv_ok.as_bytes()).entries,
        1
    );
    assert_rejects(
        ExportFormat::Csv,
        csv_ok.replace("surface,reading", "word,reading").as_bytes(),
        "header",
    );
    assert_rejects(
        ExportFormat::Csv,
        csv_ok.replace("library", "animal").as_bytes(),
        "field",
    );
    assert_rejects(
        ExportFormat::Csv,
        csv_ok.replace(",0.5,", ",abc,").as_bytes(),
        "field",
    );
    assert_rejects(
        ExportFormat::Csv,
        csv_ok.replace(",[],", ",[x],").as_bytes(),
        "field",
    );
    assert_rejects(
        ExportFormat::Csv,
        format!("{csv_ok}a,b\r\n").as_bytes(),
        "csv",
    );
    assert_rejects(ExportFormat::Csv, b"", "header");
}

#[test]
fn more_mozc_and_tab_cases() {
    // UTF-16BE with BOM is accepted by Mozc.
    let mut be = vec![0xFE, 0xFF];
    for u in format!("{MOZC_HEADER}あ\tA\t名詞\n").encode_utf16() {
        be.extend_from_slice(&u.to_be_bytes());
    }
    assert_eq!(assert_accepts(ExportFormat::Mozc, &be).entries, 1);
    // Control characters other than TAB/CR/LF.
    assert_rejects(
        ExportFormat::Mozc,
        &mozc("あ\tA\u{1}B\t名詞\n"),
        "control_char",
    );
    assert_rejects(
        ExportFormat::Mozc,
        &mozc("あ\tA\t名詞\tc\u{7}\n"),
        "control_char",
    );
    // Microsoft IME: a 5th column is an error (Mozc only warns).
    let header = "!Microsoft IME Dictionary Tool\r\n";
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom(&format!("{header}やまだ\t山田\t姓\tc\tx\r\n")),
        "columns",
    );
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom(&format!("{header}ーや\t山田\t姓\r\n")),
        "reading_start",
    );
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom(&format!("{header}!やまだ\t山田\t姓\r\n")),
        "comment_row",
    );
    assert_rejects(
        ExportFormat::MicrosoftIme,
        &encode_utf16le_bom(&format!("{header}やまだ\t山田\t姓\r")),
        "newline",
    );
    // ATOK allows up to 10 columns (comment, auto-replace, 5 candidates).
    let atok = "!!ATOK_TANGO_TEXT_HEADER_1\r\n";
    let ten = format!("{atok}あ\tA\t名詞\tc\t1\t2\t3\t4\t5\t6\r\n");
    assert_accepts(ExportFormat::Atok, &encode_utf16le_bom(&ten));
    let eleven = format!("{atok}あ\tA\t名詞\tc\t1\t2\t3\t4\t5\t6\t7\r\n");
    assert_rejects(ExportFormat::Atok, &encode_utf16le_bom(&eleven), "columns");
}

#[test]
fn more_macos_text_cases() {
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend_from_slice("やまだ,山田,人名\r\nやまだ,山田,人名\n".as_bytes());
    let report = assert_accepts(ExportFormat::MacosTextDictionary, &bom);
    let codes = report.codes();
    assert!(
        codes.contains(&"bom") && codes.contains(&"newline") && codes.contains(&"duplicate"),
        "{codes:?}"
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "こーど,Co\"de,普通名詞\n".as_bytes(),
        "quote",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "こーど,Code,普通名詞,,a b\n".as_bytes(),
        "quote",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        ",Code,普通名詞\n".as_bytes(),
        "empty_field",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "ーこ,Code,普通名詞\n".as_bytes(),
        "reading_start",
    );
    assert_rejects(
        ExportFormat::MacosTextDictionary,
        "こ,\"\u{1}\",普通名詞\n".as_bytes(),
        "control_char",
    );
}

#[test]
fn more_plist_cases() {
    let head = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n";
    let dict =
        "<dict><key>phrase</key><string>A</string><key>shortcut</key><string>あ</string></dict>";
    let doc = |body: &str| format!("{head}<plist version=\"1.0\">{body}</plist>\n");
    // Comments, processing instructions and CDATA are fine.
    let cdata = "<dict><!-- c --><key>phrase</key><string><![CDATA[A&B]]></string><key>shortcut</key><string>あ</string></dict>";
    assert_eq!(
        assert_accepts(
            ExportFormat::MacosUserDictionaryPlist,
            doc(&format!("<array>{cdata}</array>")).as_bytes()
        )
        .entries,
        1
    );

    let v11 = doc(&format!("<array>{dict}</array>"))
        .replace("version=\"1.0\" encoding", "version=\"1.1\" encoding");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        v11.as_bytes(),
        "header",
    );
    let no_doctype = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><array>{dict}</array></plist>");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        no_doctype.as_bytes(),
        "header",
    );
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        doc("<dict/>").as_bytes(),
        "structure",
    );
    let unclosed = format!("{head}<plist version=\"1.0\"><array/>");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        unclosed.as_bytes(),
        "structure",
    );
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        doc("<array><dict><string>x</string></dict></array>").as_bytes(),
        "structure",
    );
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        doc("<array><dict><key><b/></key><string>x</string></dict></array>").as_bytes(),
        "structure",
    );
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        doc("<array><dict><key>phrase</key><string>&bogus;</string></dict></array>").as_bytes(),
        "xml",
    );
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        doc("<array><dict a=b></dict></array>").as_bytes(),
        "xml",
    );
    let empty_shortcut = dict.replace("<string>あ</string>", "<string></string>");
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        doc(&format!("<array>{empty_shortcut}</array>")).as_bytes(),
        "empty_field",
    );
    let long_reading = dict.replace(
        "<string>あ</string>",
        &format!("<string>{}</string>", "あ".repeat(33)),
    );
    assert_rejects(
        ExportFormat::MacosUserDictionaryPlist,
        doc(&format!("<array>{long_reading}</array>")).as_bytes(),
        "length",
    );
}

#[test]
fn more_generic_cases() {
    let rec = r#"{"surface":"PostgreSQL","reading":"ぽすぐれ","readings":[{"kana":"ぽすぐれ","source":"lexicon","confidence":0.9}],"kind":"library","layer":"project:demo","weight":0.5,"provenance":[]}"#;
    let report = assert_accepts(ExportFormat::Jsonl, format!("{rec}\n{rec}\n").as_bytes());
    assert_eq!(report.codes(), vec!["duplicate"]);
    let csv_bad_readings = "surface,reading,readings,kind,layer,weight,provenance,comment\r\nA,あ,not-json,other,user,0.5,[],\r\n";
    assert_rejects(ExportFormat::Csv, csv_bad_readings.as_bytes(), "field");
    assert_rejects(ExportFormat::Json, b"[1,2", "json");
}
