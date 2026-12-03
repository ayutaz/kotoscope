//! The list of supported export formats.

use kotoscope_core::KotoError;
use std::fmt;
use std::str::FromStr;

/// A dictionary file format KotoScope can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ExportFormat {
    /// Mozc user dictionary text (UTF-8, tab separated).
    Mozc,
    /// Google 日本語入力 (same file format as Mozc, different header comment).
    GoogleJapaneseInput,
    /// Microsoft IME「テキスト ファイルからの登録」(UTF-16LE + BOM, CRLF).
    MicrosoftIme,
    /// macOS ユーザ辞書 property list (`phrase` / `shortcut`).
    MacosUserDictionaryPlist,
    /// macOS 追加辞書 text file (`読み,単語,品詞[,,メモ]`).
    MacosTextDictionary,
    /// ATOK 単語ファイル (`!!ATOK_TANGO_TEXT_HEADER_1`, UTF-16LE + BOM, CRLF).
    Atok,
    /// KotoScope CSV (RFC 4180).
    Csv,
    /// KotoScope JSON document.
    Json,
    /// KotoScope JSON Lines (one entry per line).
    Jsonl,
}

impl ExportFormat {
    /// Parses a CLI name such as `"mozc"`, `"google"`, `"microsoft-ime"`, `"macos"`,
    /// `"macos-text"`, `"atok"`, `"csv"`, `"json"` or `"jsonl"` (case-insensitive).
    pub fn parse(s: &str) -> Option<Self> {
        use ExportFormat::*;
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "mozc" => Mozc,
            "google" | "google-japanese-input" | "gboard-pc" => GoogleJapaneseInput,
            "microsoft-ime" | "msime" | "ms-ime" => MicrosoftIme,
            "macos" | "macos-plist" => MacosUserDictionaryPlist,
            "macos-text" => MacosTextDictionary,
            "atok" => Atok,
            "csv" => Csv,
            "json" => Json,
            "jsonl" => Jsonl,
            _ => return None,
        })
    }

    /// Canonical CLI name (accepted by [`ExportFormat::parse`]).
    pub fn name(&self) -> &'static str {
        match self {
            ExportFormat::Mozc => "mozc",
            ExportFormat::GoogleJapaneseInput => "google",
            ExportFormat::MicrosoftIme => "microsoft-ime",
            ExportFormat::MacosUserDictionaryPlist => "macos",
            ExportFormat::MacosTextDictionary => "macos-text",
            ExportFormat::Atok => "atok",
            ExportFormat::Csv => "csv",
            ExportFormat::Json => "json",
            ExportFormat::Jsonl => "jsonl",
        }
    }

    /// File extension without the dot.
    pub fn file_extension(&self) -> &'static str {
        match self {
            ExportFormat::MacosUserDictionaryPlist => "plist",
            ExportFormat::Csv => "csv",
            ExportFormat::Json => "json",
            ExportFormat::Jsonl => "jsonl",
            ExportFormat::Mozc
            | ExportFormat::GoogleJapaneseInput
            | ExportFormat::MicrosoftIme
            | ExportFormat::MacosTextDictionary
            | ExportFormat::Atok => "txt",
        }
    }

    /// Every supported format.
    pub fn all() -> &'static [ExportFormat] {
        &[
            ExportFormat::Mozc,
            ExportFormat::GoogleJapaneseInput,
            ExportFormat::MicrosoftIme,
            ExportFormat::MacosUserDictionaryPlist,
            ExportFormat::MacosTextDictionary,
            ExportFormat::Atok,
            ExportFormat::Csv,
            ExportFormat::Json,
            ExportFormat::Jsonl,
        ]
    }

    /// `true` for formats that are imported by an existing IME (not the generic
    /// KotoScope formats).
    pub fn is_ime_format(&self) -> bool {
        !matches!(
            self,
            ExportFormat::Csv | ExportFormat::Json | ExportFormat::Jsonl
        )
    }
}

impl fmt::Display for ExportFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for ExportFormat {
    type Err = KotoError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        ExportFormat::parse(s).ok_or_else(|| {
            let names: Vec<&str> = ExportFormat::all().iter().map(|f| f.name()).collect();
            KotoError::invalid_input(format!(
                "unknown export format {s:?} (expected one of: {})",
                names.join(", ")
            ))
        })
    }
}
