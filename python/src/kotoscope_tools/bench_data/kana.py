# ruff: noqa: RUF001
"""Character-class helpers for kana readings."""

from __future__ import annotations

import re
import unicodedata

CHOONPU = "ー"
_KATA_START, _KATA_END = 0x30A1, 0x30F6  # ァ..ヶ
_READING = re.compile(r"^[ぁ-ゖー]+$")
_KATA_WORD = re.compile(r"^[ァ-ヺー・＝゠]+$")
_KANJI = re.compile(r"[㐀-鿿豈-﫿々〆]")
_HIRA = re.compile(r"[ぁ-ゖ]")
_SEPARATORS = str.maketrans("", "", "・＝゠=")


def kata_to_hira(text: str) -> str:
    out = []
    for ch in text:
        code = ord(ch)
        out.append(chr(code - 0x60) if _KATA_START <= code <= _KATA_END else ch)
    return "".join(out)


def katakana_reading(surface: str) -> str:
    """Reading of a katakana term: hiragana with word separators removed."""
    return kata_to_hira(surface.translate(_SEPARATORS))


def is_reading(text: str) -> bool:
    return bool(_READING.match(text)) and text.strip(CHOONPU) != ""


def is_katakana_word(text: str) -> bool:
    if not _KATA_WORD.match(text):
        return False
    return any(_KATA_START <= ord(c) <= 0x30FA for c in text)


def has_kanji(text: str) -> bool:
    return bool(_KANJI.search(text))


def has_hiragana(text: str) -> bool:
    return bool(_HIRA.search(text))


def normalize_text(text: str) -> str:
    """Key used for duplicate / leakage detection."""
    folded = unicodedata.normalize("NFKC", text).lower()
    return "".join(
        c for c in folded if not c.isspace() and not unicodedata.category(c).startswith(("P", "S"))
    )
