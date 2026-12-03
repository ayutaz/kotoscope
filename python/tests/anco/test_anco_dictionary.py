"""KotoScope 辞書 (JSONL) → anco の user_dictionary 変換のテスト。"""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from kotoscope_tools.anco.dictionary import (
    DictionaryFormatError,
    KotoScopeEntry,
    UserDictItem,
    load_kotoscope_dictionary,
    normalize_reading,
    parse_kotoscope_dictionary,
    to_anco_user_dictionary,
)

HEADER = json.dumps({"format": "kotoscope-dictionary", "version": 1})


def _line(surface: str, *kana: str, **extra: object) -> str:
    readings = [{"kana": k, "source": "test", "confidence": 0.9} for k in kana]
    return json.dumps({"surface": surface, "readings": readings, **extra}, ensure_ascii=False)


class TestNormalizeReading:
    def test_hiragana_becomes_katakana(self) -> None:
        assert normalize_reading("くばねてぃす") == "クバネティス"

    def test_katakana_is_kept(self) -> None:
        assert normalize_reading("コトスコープ") == "コトスコープ"

    def test_long_vowel_mark_and_vu(self) -> None:
        assert normalize_reading("ゔぃーむ") == "ヴィーム"

    def test_halfwidth_katakana_is_normalized(self) -> None:
        assert normalize_reading("ｶﾞｲﾄﾞ") == "ガイド"

    def test_surrounding_whitespace_is_trimmed(self) -> None:
        assert normalize_reading(" りぽじとり ") == "リポジトリ"

    @pytest.mark.parametrize("kana", ["", " ", "github", "ぎっとHub", "こと すこーぷ", "漢字"])
    def test_non_kana_is_rejected(self, kana: str) -> None:
        assert normalize_reading(kana) is None


class TestParse:
    def test_header_and_entries(self) -> None:
        entries = parse_kotoscope_dictionary(
            [HEADER, _line("KotoScope", "ことすこーぷ", kind="product", layer="project")]
        )
        assert entries == [KotoScopeEntry(surface="KotoScope", readings=("ことすこーぷ",))]

    def test_blank_lines_are_ignored(self) -> None:
        entries = parse_kotoscope_dictionary([HEADER, "", _line("A", "えー"), " "])
        assert [e.surface for e in entries] == ["A"]

    def test_missing_header_is_an_error(self) -> None:
        with pytest.raises(DictionaryFormatError, match="header"):
            parse_kotoscope_dictionary([_line("A", "えー")])

    def test_wrong_format_name_is_an_error(self) -> None:
        with pytest.raises(DictionaryFormatError, match="header"):
            parse_kotoscope_dictionary([json.dumps({"format": "other", "version": 1})])

    def test_unsupported_version_is_an_error(self) -> None:
        bad = json.dumps({"format": "kotoscope-dictionary", "version": 2})
        with pytest.raises(DictionaryFormatError, match="version"):
            parse_kotoscope_dictionary([bad])

    def test_empty_input_is_an_error(self) -> None:
        with pytest.raises(DictionaryFormatError, match="header"):
            parse_kotoscope_dictionary([])

    def test_entry_without_surface_is_an_error_with_line_number(self) -> None:
        bad = json.dumps({"readings": [{"kana": "あ"}]})
        with pytest.raises(DictionaryFormatError, match="line 3"):
            parse_kotoscope_dictionary([HEADER, _line("A", "えー"), bad])

    def test_entry_with_bad_readings_is_an_error(self) -> None:
        bad = json.dumps({"surface": "A", "readings": "えー"})
        with pytest.raises(DictionaryFormatError, match="readings"):
            parse_kotoscope_dictionary([HEADER, bad])

    def test_invalid_json_is_an_error(self) -> None:
        with pytest.raises(DictionaryFormatError, match="line 2"):
            parse_kotoscope_dictionary([HEADER, "{not json"])

    def test_only_surface_and_kana_are_required(self) -> None:
        line = json.dumps({"surface": "A", "readings": [{"kana": "えー"}]})
        assert parse_kotoscope_dictionary([HEADER, line])[0].readings == ("えー",)

    def test_load_from_file(self, tmp_path: Path) -> None:
        path = tmp_path / "d.jsonl"
        path.write_text("\n".join([HEADER, _line("型安全", "かたあんぜん")]) + "\n", "utf-8")
        assert load_kotoscope_dictionary(path)[0].surface == "型安全"


class TestToAnco:
    def test_one_item_per_reading(self) -> None:
        entry = KotoScopeEntry(surface="Kubernetes", readings=("くばねてぃす", "くーべねてぃす"))
        result = to_anco_user_dictionary([entry])
        assert result.items == [
            UserDictItem(word="Kubernetes", reading="クバネティス"),
            UserDictItem(word="Kubernetes", reading="クーベネティス"),
        ]
        assert result.skipped == []

    def test_duplicates_are_removed_keeping_order(self) -> None:
        entries = [
            KotoScopeEntry(surface="A", readings=("えー", "エー")),
            KotoScopeEntry(surface="B", readings=("びー",)),
            KotoScopeEntry(surface="A", readings=("えー",)),
        ]
        items = to_anco_user_dictionary(entries).items
        assert items == [UserDictItem("A", "エー"), UserDictItem("B", "ビー")]

    def test_non_kana_readings_are_reported_as_skipped(self) -> None:
        entry = KotoScopeEntry(surface="GitHub", readings=("github", "ぎっとはぶ"))
        result = to_anco_user_dictionary([entry])
        assert result.items == [UserDictItem("GitHub", "ギットハブ")]
        assert len(result.skipped) == 1
        assert result.skipped[0].surface == "GitHub"
        assert result.skipped[0].kana == "github"

    def test_empty_surface_is_skipped(self) -> None:
        result = to_anco_user_dictionary([KotoScopeEntry(surface=" ", readings=("あ",))])
        assert result.items == []
        assert result.skipped[0].reason == "empty surface"

    def test_item_json_matches_anco_keys(self) -> None:
        assert UserDictItem("型安全", "カタアンゼン").to_json() == {
            "word": "型安全",
            "reading": "カタアンゼン",
        }
