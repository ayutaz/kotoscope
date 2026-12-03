"""KotoScope 辞書 (JSONL エクスポート) を anco の ``user_dictionary`` に変換する。

anco 側の形式 (固定コミットの ``Sources/CliTool/Subcommands/EvaluateCommand.swift`` で確認):

- 評価 JSON の各項目の ``user_dictionary`` は ``[{"word": str, "reading": str, "hint": str?}]``。
- ``reading`` は anco 内で ``toKatakana()`` されるので、ひらがな・カタカナのどちらでもよい。
  ここでは比較を簡単にするためカタカナにそろえる。
- 品詞は指定できない。anco が固有名詞 (``CIDData.固有名詞``) ・スコア ``-10`` で固定して登録する。
- ``hint`` は読まれるだけで変換には使われない。出力しない。

KotoScope 辞書はまだ実装中なので、ヘッダ以外は ``surface`` と ``readings[].kana`` だけに依存する。
"""

from __future__ import annotations

import json
import unicodedata
from collections.abc import Iterable, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

FORMAT_NAME = "kotoscope-dictionary"
SUPPORTED_VERSIONS = frozenset({1})

_LONG_VOWEL = "ー"  # ー


class DictionaryFormatError(ValueError):
    """KotoScope 辞書の形式が想定と違う。"""


@dataclass(frozen=True)
class KotoScopeEntry:
    """KotoScope 辞書の 1 エントリ (このアダプタが使う部分だけ)。"""

    surface: str
    readings: tuple[str, ...]


@dataclass(frozen=True)
class UserDictItem:
    """anco の ``user_dictionary`` の 1 項目。"""

    word: str
    reading: str

    def to_json(self) -> dict[str, str]:
        return {"word": self.word, "reading": self.reading}


@dataclass(frozen=True)
class SkippedReading:
    surface: str
    kana: str
    reason: str


@dataclass
class ConversionResult:
    items: list[UserDictItem] = field(default_factory=list)
    skipped: list[SkippedReading] = field(default_factory=list)


def _is_katakana_reading_char(ch: str) -> bool:
    # カタカナ (ァ..ヺ) と長音記号。中黒 (・) など記号はかな入力で打たない前提で受け付けない。
    return "ァ" <= ch <= "ヺ" or ch == _LONG_VOWEL


def to_katakana(text: str) -> str:
    """ひらがな (ぁ..ゖ) をカタカナに変える。ほかの文字はそのまま。"""
    return "".join(chr(ord(ch) + 0x60) if "ぁ" <= ch <= "ゖ" else ch for ch in text)


def normalize_reading(kana: str) -> str | None:
    """読みを anco に渡すカタカナに正規化する。かな以外を含むときは ``None``。

    NFKC で半角カナを全角にそろえ、前後の空白を落としてからカタカナにする。
    英字の読み (例: ``github``) は、anco evaluate の入力 (ひらがな) と一致しえないので受け付けない。
    """
    text = to_katakana(unicodedata.normalize("NFKC", kana).strip())
    if not text or not all(_is_katakana_reading_char(ch) for ch in text):
        return None
    return text


def _parse_header(line: str) -> None:
    try:
        header = json.loads(line)
    except json.JSONDecodeError as e:
        raise DictionaryFormatError(f"line 1: header is not valid JSON: {e}") from e
    if not isinstance(header, dict) or header.get("format") != FORMAT_NAME:
        raise DictionaryFormatError(
            f'line 1: header must be {{"format": "{FORMAT_NAME}", "version": 1}}'
        )
    if header.get("version") not in SUPPORTED_VERSIONS:
        raise DictionaryFormatError(
            f"line 1: unsupported version {header.get('version')!r} "
            f"(supported: {sorted(SUPPORTED_VERSIONS)})"
        )


def _parse_entry(obj: Any, lineno: int) -> KotoScopeEntry:
    if not isinstance(obj, dict):
        raise DictionaryFormatError(f"line {lineno}: entry must be a JSON object")
    surface = obj.get("surface")
    if not isinstance(surface, str):
        raise DictionaryFormatError(f"line {lineno}: 'surface' must be a string")
    readings = obj.get("readings")
    if not isinstance(readings, list):
        raise DictionaryFormatError(f"line {lineno}: 'readings' must be a list")
    kanas: list[str] = []
    for r in readings:
        if not isinstance(r, dict) or not isinstance(r.get("kana"), str):
            raise DictionaryFormatError(
                f"line {lineno}: each item of 'readings' must have a string 'kana'"
            )
        kanas.append(r["kana"])
    return KotoScopeEntry(surface=surface, readings=tuple(kanas))


def parse_kotoscope_dictionary(lines: Iterable[str]) -> list[KotoScopeEntry]:
    """JSONL の行 (先頭がヘッダ) を読んでエントリのリストにする。空行は無視する。"""
    entries: list[KotoScopeEntry] = []
    seen_header = False
    for lineno, raw in enumerate(lines, start=1):
        line = raw.strip()
        if not seen_header:
            if not line:
                raise DictionaryFormatError("line 1: header is missing (empty first line)")
            _parse_header(line)
            seen_header = True
            continue
        if not line:
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError as e:
            raise DictionaryFormatError(f"line {lineno}: invalid JSON: {e}") from e
        entries.append(_parse_entry(obj, lineno))
    if not seen_header:
        raise DictionaryFormatError("header is missing (empty file)")
    return entries


def load_kotoscope_dictionary(path: Path) -> list[KotoScopeEntry]:
    with path.open(encoding="utf-8") as f:
        return parse_kotoscope_dictionary(f)


def to_anco_user_dictionary(entries: Sequence[KotoScopeEntry]) -> ConversionResult:
    """エントリを anco の ``user_dictionary`` 項目に変換する。

    読みごとに 1 項目を作り、``(word, reading)`` の重複は最初の 1 件だけ残す。
    使えない読みは捨てずに ``skipped`` に理由つきで残す (呼び出し側で報告する)。
    """
    result = ConversionResult()
    seen: set[UserDictItem] = set()
    for entry in entries:
        surface = entry.surface.strip()
        if not surface:
            for kana in entry.readings or ("",):
                result.skipped.append(SkippedReading(entry.surface, kana, "empty surface"))
            continue
        for kana in entry.readings:
            reading = normalize_reading(kana)
            if reading is None:
                result.skipped.append(SkippedReading(surface, kana, "reading is not kana"))
                continue
            item = UserDictItem(word=surface, reading=reading)
            if item not in seen:
                seen.add(item)
                result.items.append(item)
    return result
