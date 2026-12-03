mod common;

use common::*;
use kotoscope_core::{Layer, TermKind};
use kotoscope_export::schema::{ExportDocument, ExportRecord, CSV_COLUMNS};
use kotoscope_export::{
    guess_ime_type, ExportFormat, ExportOptions, Field, LengthUnit, MozcImeType, SkipReason,
};

const TAB_FORMATS: [ExportFormat; 4] = [
    ExportFormat::Mozc,
    ExportFormat::GoogleJapaneseInput,
    ExportFormat::MicrosoftIme,
    ExportFormat::Atok,
];

fn reasons(report: &kotoscope_export::ExportReport) -> Vec<SkipReason> {
    report.skipped.iter().map(|s| s.reason.clone()).collect()
}

#[test]
fn mozc_rows_are_tab_separated_utf8_lf_with_mozc_header() {
    let entries = vec![simple(
        "PostgreSQL",
        "ぽすとぐれすきゅーえる",
        TermKind::Library,
    )];
    let (out, report) = run(&entries, ExportFormat::Mozc, &ExportOptions::default());
    assert_eq!(report.written, 1);
    let s = String::from_utf8(out).unwrap();
    assert!(!s.contains('\r'));
    assert!(!s.starts_with('\u{FEFF}'));
    let first = s.lines().next().unwrap();
    assert!(first.starts_with('#'));
    assert_eq!(guess_ime_type(first), MozcImeType::Mozc);
    assert!(s.ends_with("ぽすとぐれすきゅーえる\tPostgreSQL\t固有名詞\n"));
}

#[test]
fn google_header_is_also_detected_as_mozc() {
    let entries = vec![simple("要件定義", "ようけんていぎ", TermKind::BusinessTerm)];
    let (out, _) = run(
        &entries,
        ExportFormat::GoogleJapaneseInput,
        &ExportOptions::default(),
    );
    let s = String::from_utf8(out).unwrap();
    assert_eq!(guess_ime_type(s.lines().next().unwrap()), MozcImeType::Mozc);
    assert!(!s.to_lowercase().starts_with("# gboard"));
}

#[test]
fn ms_ime_is_utf16le_bom_crlf_with_header() {
    let entries = vec![simple("山田太郎", "やまだたろう", TermKind::Person)];
    let (out, report) = run(
        &entries,
        ExportFormat::MicrosoftIme,
        &ExportOptions::default(),
    );
    assert_eq!(report.written, 1);
    assert_eq!(&out[..2], &[0xFF, 0xFE]);
    let s = text(ExportFormat::MicrosoftIme, &out);
    assert!(s.starts_with("!Microsoft IME Dictionary Tool\r\n"));
    assert_eq!(
        guess_ime_type(s.split("\r\n").next().unwrap()),
        MozcImeType::MsIme
    );
    assert_eq!(
        s.matches('\n').count(),
        s.matches("\r\n").count(),
        "only CRLF"
    );
    assert!(s.ends_with("やまだたろう\t山田太郎\t人名\r\n"));
}

#[test]
fn atok_is_utf16le_bom_crlf_with_atok_header() {
    let entries = vec![simple(
        "コトスコープ社",
        "ことすこーぷしゃ",
        TermKind::Organization,
    )];
    let (out, _) = run(&entries, ExportFormat::Atok, &ExportOptions::default());
    assert_eq!(&out[..2], &[0xFF, 0xFE]);
    let s = text(ExportFormat::Atok, &out);
    assert!(s.starts_with("!!ATOK_TANGO_TEXT_HEADER_1\r\n"));
    assert_eq!(
        guess_ime_type("!!ATOK_TANGO_TEXT_HEADER_1"),
        MozcImeType::Atok
    );
    assert_eq!(s.matches('\n').count(), s.matches("\r\n").count());
    assert!(s.ends_with("ことすこーぷしゃ\tコトスコープ社\t固有組織\r\n"));
}

#[test]
fn disabled_entries_are_not_written() {
    let mut e = simple("無効語", "むこうご", TermKind::Other);
    e.enabled = false;
    for f in ExportFormat::all() {
        let (out, report) = run(std::slice::from_ref(&e), *f, &ExportOptions::default());
        assert_eq!(report.written, 0, "{f}");
        assert_eq!(report.disabled, 1, "{f}");
        assert!(report.skipped.is_empty(), "{f}");
        assert!(!text(*f, &out).contains("無効語"), "{f}");
    }
}

#[test]
fn rows_are_sorted_by_reading_then_surface_regardless_of_input_order() {
    let entries = vec![
        simple("B", "いい", TermKind::Other),
        simple("Z", "ああ", TermKind::Other),
        simple("A", "いい", TermKind::Other),
    ];
    let mut reversed = entries.clone();
    reversed.reverse();
    for f in ExportFormat::all() {
        let (a, _) = run(&entries, *f, &ExportOptions::default());
        let (b, _) = run(&reversed, *f, &ExportOptions::default());
        assert_eq!(a, b, "{f} must be deterministic");
    }
    let (out, _) = run(&entries, ExportFormat::Mozc, &ExportOptions::default());
    assert_eq!(
        data_lines(ExportFormat::Mozc, &out),
        vec!["ああ\tZ\t名詞", "いい\tA\t名詞", "いい\tB\t名詞"]
    );
}

#[test]
fn duplicate_rows_are_written_once() {
    let a = simple("PostgreSQL", "ぽすぐれ", TermKind::Library);
    let mut b = a.clone();
    b.layer = Layer::user();
    let (out, report) = run(
        &[a.clone(), b.clone()],
        ExportFormat::Mozc,
        &ExportOptions::default(),
    );
    assert_eq!(data_lines(ExportFormat::Mozc, &out).len(), 1);
    assert_eq!(report.written, 1);
    assert_eq!(reasons(&report), vec![SkipReason::Duplicate]);
    // Different part of speech -> different row.
    let mut c = a.clone();
    c.kind = TermKind::TechTerm;
    let (out, _) = run(
        &[a.clone(), c],
        ExportFormat::Mozc,
        &ExportOptions::default(),
    );
    assert_eq!(data_lines(ExportFormat::Mozc, &out).len(), 2);
    // Generic formats keep entries of different layers apart.
    let (_, report) = run(&[a, b], ExportFormat::Jsonl, &ExportOptions::default());
    assert_eq!(report.written, 2);
}

#[test]
fn plist_deduplicates_on_reading_and_surface_only() {
    let a = simple("PostgreSQL", "ぽすぐれ", TermKind::Library);
    let mut c = a.clone();
    c.kind = TermKind::TechTerm;
    let (_, report) = run(
        &[a, c],
        ExportFormat::MacosUserDictionaryPlist,
        &ExportOptions::default(),
    );
    assert_eq!(report.written, 1);
    assert_eq!(reasons(&report), vec![SkipReason::Duplicate]);
}

#[test]
fn control_characters_are_skipped_with_reason() {
    for f in ExportFormat::all() {
        let entries = vec![
            simple("tab\tword", "たぶ", TermKind::Other),
            simple("改行", "かい\nぎょう", TermKind::Other),
        ];
        let (out, report) = run(&entries, *f, &ExportOptions::default());
        assert_eq!(report.written, 0, "{f}");
        assert_eq!(
            reasons(&report),
            vec![
                SkipReason::ControlCharacter {
                    field: Field::Surface
                },
                SkipReason::ControlCharacter {
                    field: Field::Reading
                },
            ],
            "{f}"
        );
        assert!(!text(*f, &out).contains("tab"), "{f}");
    }
}

#[test]
fn empty_fields_are_skipped() {
    let mut no_reading = simple("無読", "x", TermKind::Other);
    no_reading.readings.clear();
    let entries = vec![
        simple("", "から", TermKind::Other),
        simple("空", "", TermKind::Other),
        no_reading,
    ];
    for f in ExportFormat::all() {
        let (_, report) = run(&entries, *f, &ExportOptions::default());
        assert_eq!(report.written, 0, "{f}");
        assert_eq!(
            reasons(&report),
            vec![
                SkipReason::Empty {
                    field: Field::Surface
                },
                SkipReason::Empty {
                    field: Field::Reading
                },
                SkipReason::Empty {
                    field: Field::Reading
                },
            ],
            "{f}"
        );
    }
}

#[test]
fn reading_starting_with_comment_marker_is_skipped() {
    let e = simple("ハッシュ", "#はっしゅ", TermKind::Other);
    for f in [ExportFormat::Mozc, ExportFormat::GoogleJapaneseInput] {
        let (_, report) = run(std::slice::from_ref(&e), f, &ExportOptions::default());
        assert_eq!(
            reasons(&report),
            vec![SkipReason::CommentMarkerAtLineStart { marker: '#' }]
        );
    }
    let e = simple("ビックリ", "!びっくり", TermKind::Other);
    for f in [ExportFormat::MicrosoftIme, ExportFormat::Atok] {
        let (_, report) = run(std::slice::from_ref(&e), f, &ExportOptions::default());
        assert_eq!(
            reasons(&report),
            vec![SkipReason::CommentMarkerAtLineStart { marker: '!' }]
        );
    }
}

#[test]
fn readings_must_be_hiragana_or_choonpu() {
    let entries = vec![
        simple("漢字", "かん字", TermKind::Other),
        simple("カナ", "カナ", TermKind::Other),
        simple("空白", "くう はく", TermKind::Other),
        simple("踊り字", "ゝ", TermKind::Other),
        simple("長音", "ーあ", TermKind::Other),
        simple("ゔぁ", "ゔぁー", TermKind::Other),
    ];
    fn reason_for(report: &kotoscope_export::ExportReport, surface: &str) -> Option<SkipReason> {
        report
            .skipped
            .iter()
            .find(|s| s.surface == surface)
            .map(|s| s.reason.clone())
    }
    for f in ExportFormat::all() {
        let (_, report) = run(&entries, *f, &ExportOptions::default());
        let inv = |ch| {
            Some(SkipReason::InvalidCharacter {
                field: Field::Reading,
                ch,
            })
        };
        assert_eq!(reason_for(&report, "漢字"), inv('字'), "{f}");
        assert_eq!(reason_for(&report, "カナ"), inv('カ'), "{f}");
        assert_eq!(reason_for(&report, "空白"), inv(' '), "{f}");
        assert_eq!(
            reason_for(&report, "長音"),
            Some(SkipReason::InvalidReadingStart { ch: 'ー' }),
            "{f}"
        );
        assert_eq!(reason_for(&report, "ゔぁ"), None, "{f}");
        // ゝ is hiragana for KotoScope but outside the reading range every IME is
        // known to accept (Mozc: U+3041..U+3096), so only the generic formats keep it.
        if f.is_ime_format() {
            assert_eq!(reason_for(&report, "踊り字"), inv('ゝ'), "{f}");
            assert_eq!(report.written, 1, "{f}");
        } else {
            assert_eq!(reason_for(&report, "踊り字"), None, "{f}");
            assert_eq!(report.written, 2, "{f}");
        }
    }
}

#[test]
fn mozc_limits_fields_to_300_utf8_bytes() {
    let ok = simple(&"漢".repeat(100), "かん", TermKind::Other); // 300 bytes
    let ng = simple(&"漢".repeat(101), "かんかん", TermKind::Other); // 303 bytes
    let (_, report) = run(&[ok, ng], ExportFormat::Mozc, &ExportOptions::default());
    assert_eq!(report.written, 1);
    assert_eq!(
        reasons(&report),
        vec![SkipReason::TooLong {
            field: Field::Surface,
            limit: 300,
            actual: 303,
            unit: LengthUnit::Bytes
        }]
    );
    let long_reading = simple("長", &"あ".repeat(101), TermKind::Other);
    let (_, report) = run(
        &[long_reading],
        ExportFormat::Mozc,
        &ExportOptions::default(),
    );
    assert_eq!(
        reasons(&report),
        vec![SkipReason::TooLong {
            field: Field::Reading,
            limit: 300,
            actual: 303,
            unit: LengthUnit::Bytes
        }]
    );
}

#[test]
fn atok_and_macos_limit_readings_to_32_chars() {
    let ok = simple("長い", &"あ".repeat(32), TermKind::Other);
    let ng = simple("長すぎ", &"い".repeat(33), TermKind::Other);
    for f in [
        ExportFormat::Atok,
        ExportFormat::MicrosoftIme,
        ExportFormat::MacosTextDictionary,
        ExportFormat::MacosUserDictionaryPlist,
    ] {
        let (_, report) = run(&[ok.clone(), ng.clone()], f, &ExportOptions::default());
        assert_eq!(report.written, 1, "{f}");
        assert_eq!(
            reasons(&report),
            vec![SkipReason::TooLong {
                field: Field::Reading,
                limit: 32,
                actual: 33,
                unit: LengthUnit::Chars
            }],
            "{f}"
        );
    }
}

#[test]
fn surface_limits_per_format() {
    let cases = [
        (ExportFormat::Atok, 100),
        (ExportFormat::MicrosoftIme, 60),
        (ExportFormat::MacosTextDictionary, 64),
        (ExportFormat::MacosUserDictionaryPlist, 64),
    ];
    for (f, limit) in cases {
        let ok = simple(&"字".repeat(limit), "あ", TermKind::Other);
        let ng = simple(&"字".repeat(limit + 1), "い", TermKind::Other);
        let (_, report) = run(&[ok, ng], f, &ExportOptions::default());
        assert_eq!(report.written, 1, "{f}");
        assert_eq!(
            reasons(&report),
            vec![SkipReason::TooLong {
                field: Field::Surface,
                limit,
                actual: limit + 1,
                unit: LengthUnit::Chars
            }],
            "{f}"
        );
    }
}

#[test]
fn min_confidence_and_all_readings() {
    let e = entry(
        "PostgreSQL",
        &[
            ("ぽすとぐれすきゅーえる", 0.9),
            ("ぽすぐれ", 0.5),
            ("ぽす", 0.1),
        ],
        TermKind::Library,
    );
    let primary_only = ExportOptions {
        min_confidence: 0.3,
        ..ExportOptions::default()
    };
    let (out, report) = run(std::slice::from_ref(&e), ExportFormat::Mozc, &primary_only);
    assert_eq!(
        data_lines(ExportFormat::Mozc, &out),
        vec!["ぽすとぐれすきゅーえる\tPostgreSQL\t固有名詞"]
    );
    assert!(report.skipped.is_empty());

    let all = ExportOptions {
        all_readings: true,
        ..primary_only.clone()
    };
    let (out, report) = run(std::slice::from_ref(&e), ExportFormat::Mozc, &all);
    assert_eq!(
        data_lines(ExportFormat::Mozc, &out),
        vec![
            "ぽすぐれ\tPostgreSQL\t固有名詞",
            "ぽすとぐれすきゅーえる\tPostgreSQL\t固有名詞"
        ]
    );
    assert_eq!(report.skipped.len(), 1);
    assert_eq!(report.skipped[0].reading, "ぽす");
    assert_eq!(
        report.skipped[0].reason,
        SkipReason::BelowMinConfidence {
            confidence: 0.1,
            min: 0.3
        }
    );

    // A low-confidence primary reading is not replaced by a secondary one.
    let low = entry("低", &[("ひく", 0.1), ("てい", 0.9)], TermKind::Other);
    let (_, report) = run(&[low], ExportFormat::Mozc, &primary_only);
    assert_eq!(report.written, 0);

    // Generic formats: readings[] follows all_readings and min_confidence.
    let mut out = Vec::new();
    kotoscope_export::export(
        std::slice::from_ref(&e),
        ExportFormat::Jsonl,
        &all,
        &mut out,
    )
    .unwrap();
    let rec: ExportRecord = serde_json::from_slice(out.trim_ascii_end()).unwrap();
    assert_eq!(rec.reading, "ぽすとぐれすきゅーえる");
    let kana: Vec<_> = rec.readings.iter().map(|r| r.kana.as_str()).collect();
    assert_eq!(kana, vec!["ぽすとぐれすきゅーえる", "ぽすぐれ"]);
    let (out, _) = run(std::slice::from_ref(&e), ExportFormat::Jsonl, &primary_only);
    let rec: ExportRecord = serde_json::from_slice(out.trim_ascii_end()).unwrap();
    assert_eq!(rec.readings.len(), 1);
}

#[test]
fn invalid_confidence_is_skipped() {
    let e = entry("変", &[("へん", f32::NAN)], TermKind::Other);
    let (_, report) = run(&[e], ExportFormat::Mozc, &ExportOptions::default());
    assert_eq!(reasons(&report), vec![SkipReason::InvalidConfidence]);
}

#[test]
fn comments_are_optional_sanitized_and_truncated() {
    let mut e = simple("要件定義", "ようけんていぎ", TermKind::BusinessTerm);
    e.comment = Some("業務\t用語\n".to_string());
    let (out, _) = run(
        std::slice::from_ref(&e),
        ExportFormat::Mozc,
        &ExportOptions::default(),
    );
    assert_eq!(
        data_lines(ExportFormat::Mozc, &out),
        vec!["ようけんていぎ\t要件定義\t名詞"]
    );

    let with = ExportOptions {
        include_comment: true,
        ..ExportOptions::default()
    };
    for f in TAB_FORMATS {
        let (out, _) = run(std::slice::from_ref(&e), f, &with);
        let lines = data_lines(f, &out);
        let cols: Vec<_> = lines[0].split('\t').collect();
        assert_eq!(cols.len(), 4, "{f}");
        assert_eq!(
            cols[3], "業務 用語 / KotoScope project:demo business_term",
            "{f}"
        );
    }

    e.comment = Some("あ".repeat(200)); // 600 bytes
    let (out, _) = run(std::slice::from_ref(&e), ExportFormat::Mozc, &with);
    let lines = data_lines(ExportFormat::Mozc, &out);
    let comment = lines[0].split('\t').nth(3).unwrap();
    assert!(comment.len() <= 300);
    assert_eq!(comment, "あ".repeat(100));
    let (out, _) = run(std::slice::from_ref(&e), ExportFormat::Atok, &with);
    let lines = data_lines(ExportFormat::Atok, &out);
    assert_eq!(lines[0].split('\t').nth(3).unwrap().chars().count(), 100);
}

#[test]
fn macos_text_quotes_and_drops_memo_when_line_too_long() {
    let mut e = simple("Code Review, v2", "こーどれびゅー", TermKind::TechTerm);
    e.comment = Some("メモ".to_string());
    let mut q = simple("say \"hi\"", "せいはい", TermKind::Other);
    q.comment = Some("a,b".to_string());
    let with = ExportOptions {
        include_comment: true,
        ..ExportOptions::default()
    };
    let (out, _) = run(&[e, q], ExportFormat::MacosTextDictionary, &with);
    let s = String::from_utf8(out).unwrap();
    assert_eq!(
        s,
        "こーどれびゅー,\"Code Review, v2\",普通名詞,,\"メモ / KotoScope project:demo tech_term\"\n\
         せいはい,\"say \"\"hi\"\"\",普通名詞,,\"a,b / KotoScope project:demo other\"\n"
    );

    let mut long = simple(&"字".repeat(64), &"あ".repeat(32), TermKind::Other);
    long.comment = Some("x".repeat(40));
    let (out, report) = run(
        std::slice::from_ref(&long),
        ExportFormat::MacosTextDictionary,
        &with,
    );
    let s = String::from_utf8(out).unwrap();
    assert_eq!(report.written, 1);
    assert_eq!(
        s,
        format!("{},{},普通名詞\n", "あ".repeat(32), "字".repeat(64))
    );
    assert!(s.trim_end().chars().count() <= 127);
}

#[test]
fn macos_text_line_limit_skips_rows_that_cannot_fit() {
    // 32 + 1 + (64 quoted with many quotes) ... build a surface whose quoted form is too long.
    let surface = "\"".repeat(60);
    let e = simple(&surface, &"あ".repeat(32), TermKind::Other);
    let (_, report) = run(
        &[e],
        ExportFormat::MacosTextDictionary,
        &ExportOptions::default(),
    );
    assert_eq!(report.written, 0);
    match &report.skipped[0].reason {
        SkipReason::TooLong {
            field: Field::Line,
            limit: 127,
            unit: LengthUnit::Chars,
            actual,
        } => {
            assert!(*actual > 127)
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn plist_escapes_xml() {
    let e = simple("AT&T <x>", "えーてぃーあんどてぃー", TermKind::Brand);
    let (out, _) = run(
        &[e],
        ExportFormat::MacosUserDictionaryPlist,
        &ExportOptions::default(),
    );
    let s = String::from_utf8(out).unwrap();
    assert!(s.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC"));
    assert!(s.contains("<string>AT&amp;T &lt;x&gt;</string>"));
    assert!(s.contains("<key>shortcut</key>"));
    assert!(s.ends_with("</plist>\n"));
}

#[test]
fn plist_rejects_noncharacters() {
    let e = simple("bad\u{FFFE}", "ばっど", TermKind::Other);
    let (_, report) = run(
        &[e],
        ExportFormat::MacosUserDictionaryPlist,
        &ExportOptions::default(),
    );
    assert_eq!(
        reasons(&report),
        vec![SkipReason::InvalidCharacter {
            field: Field::Surface,
            ch: '\u{FFFE}'
        }]
    );
}

#[test]
fn json_document_shape() {
    let mut e = simple("PostgreSQL", "ぽすぐれ", TermKind::Library);
    e.comment = Some("DB".to_string());
    let (out, report) = run(
        std::slice::from_ref(&e),
        ExportFormat::Json,
        &ExportOptions::default(),
    );
    assert_eq!(report.written, 1);
    let doc: ExportDocument = serde_json::from_slice(&out).unwrap();
    assert_eq!(doc.format, "kotoscope-export");
    assert_eq!(doc.version, 1);
    assert_eq!(doc.entries[0].layer, "project:demo");
    assert_eq!(doc.entries[0].comment, None);
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v["entries"][0]["kind"], "library");
    assert_eq!(v["entries"][0]["readings"][0]["source"], "lexicon");

    let with = ExportOptions {
        include_comment: true,
        ..ExportOptions::default()
    };
    let (out, _) = run(&[e], ExportFormat::Json, &with);
    let doc: ExportDocument = serde_json::from_slice(&out).unwrap();
    assert_eq!(doc.entries[0].comment.as_deref(), Some("DB"));

    let (out, _) = run(&[], ExportFormat::Json, &with);
    let doc: ExportDocument = serde_json::from_slice(&out).unwrap();
    assert!(doc.entries.is_empty());
}

#[test]
fn generic_formats_skip_invalid_weight() {
    let mut e = simple("重", "おもみ", TermKind::Other);
    e.weight = f32::NAN;
    let mut e2 = simple("重2", "おもみに", TermKind::Other);
    e2.weight = 1.5;
    for f in [ExportFormat::Csv, ExportFormat::Json, ExportFormat::Jsonl] {
        let (_, report) = run(&[e.clone(), e2.clone()], f, &ExportOptions::default());
        assert_eq!(
            reasons(&report),
            vec![SkipReason::InvalidWeight, SkipReason::InvalidWeight],
            "{f}"
        );
    }
    // IME formats do not carry the weight, so it does not matter there.
    let (_, report) = run(&[e], ExportFormat::Mozc, &ExportOptions::default());
    assert_eq!(report.written, 1);
}

#[test]
fn csv_is_rfc4180_with_fixed_columns() {
    let e = simple("Code Review, v2", "こーどれびゅー", TermKind::TechTerm);
    let (out, _) = run(&[e], ExportFormat::Csv, &ExportOptions::default());
    let s = String::from_utf8(out.clone()).unwrap();
    assert!(s.starts_with(&format!("{}\r\n", CSV_COLUMNS.join(","))));
    let mut rdr = csv::Reader::from_reader(out.as_slice());
    let rows: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(&rows[0][0], "Code Review, v2");
    assert_eq!(&rows[0][1], "こーどれびゅー");
    assert_eq!(&rows[0][3], "tech_term");
    assert_eq!(&rows[0][4], "project:demo");
    assert_eq!(&rows[0][5], "0.5");
    assert_eq!(&rows[0][6], "[]");
    assert_eq!(&rows[0][7], "");
}

#[test]
fn write_errors_are_returned() {
    struct Failing;
    impl std::io::Write for Failing {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("disk full"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let e = simple("要件定義", "ようけんていぎ", TermKind::BusinessTerm);
    for f in ExportFormat::all() {
        let r = kotoscope_export::export(
            std::slice::from_ref(&e),
            *f,
            &ExportOptions::default(),
            &mut Failing,
        );
        assert!(r.is_err(), "{f}");
    }
}

#[test]
fn generic_formats_skip_malformed_layers_and_duplicates() {
    let mut bad = simple("層", "そう", TermKind::Other);
    bad.layer = kotoscope_core::Layer {
        kind: kotoscope_core::LayerKind::Project,
        scope: None,
    };
    let a = simple("同じ", "おなじ", TermKind::Other);
    let mut b = a.clone();
    b.weight = 0.9; // same key (reading, surface, kind, layer), different content
    for f in [ExportFormat::Csv, ExportFormat::Json, ExportFormat::Jsonl] {
        let (out, report) = run(
            &[bad.clone(), a.clone(), b.clone()],
            f,
            &ExportOptions::default(),
        );
        assert_eq!(report.written, 1, "{f}");
        assert_eq!(
            reasons(&report),
            vec![SkipReason::InvalidLayer, SkipReason::Duplicate],
            "{f}"
        );
        // The kept record does not depend on input order (smallest serialized form wins).
        let (out2, _) = run(&[b.clone(), a.clone()], f, &ExportOptions::default());
        assert_eq!(out, out2, "{f}");
    }
    // IME formats ignore the layer except in the comment.
    let (_, report) = run(&[bad], ExportFormat::Mozc, &ExportOptions::default());
    assert_eq!(report.written, 1);
}

#[test]
fn write_errors_in_the_middle_of_the_output_are_returned() {
    struct FailAfter(usize);
    impl std::io::Write for FailAfter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            if buf.len() > self.0 {
                return Err(std::io::Error::other("disk full"));
            }
            self.0 -= buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let entries: Vec<_> = (0..400)
        .map(|i| {
            simple(
                &format!("語{i}"),
                &format!("ご{}", "あ".repeat(i % 20)),
                TermKind::Other,
            )
        })
        .collect();
    for f in ExportFormat::all() {
        for budget in [0, 300, 5_000] {
            let r = kotoscope_export::export(
                &entries,
                *f,
                &ExportOptions::default(),
                &mut FailAfter(budget),
            );
            let err = r.expect_err("must fail");
            assert_eq!(
                err.code,
                kotoscope_core::ErrorCode::Io,
                "{f} {budget}: {err}"
            );
        }
    }
}

#[test]
fn format_from_str_lists_valid_names() {
    let f: ExportFormat = "atok".parse().unwrap();
    assert_eq!(f, ExportFormat::Atok);
    let err = "kotoeri".parse::<ExportFormat>().unwrap_err();
    assert_eq!(err.code, kotoscope_core::ErrorCode::InvalidInput);
    assert!(err
        .message
        .contains("mozc, google, microsoft-ime, macos, macos-text, atok, csv, json, jsonl"));
}
