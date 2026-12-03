"""Readings of Japanese text agreed by two independent morphological analyzers.

Sudachi (sudachipy + sudachidict_core, Apache-2.0) and UniDic (fugashi + unidic-lite;
MIT wrapper, UniDic 2.1.2 under BSD-3-Clause). A segment is kept only when both give
the same reading. Kana in the source text are read as written (katakana -> hiragana),
so only kanji readings depend on the analyzers.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Protocol

from .kana import has_kanji, is_katakana_word, is_reading, kata_to_hira, katakana_reading

_HIRA_WORD = re.compile(r"^[ぁ-ゖー]+$")
_KANJI_KANA = re.compile(r"^[㐀-鿿豈-﫿々〆ぁ-ゖァ-ヺー]+$")


@dataclass(frozen=True)
class Token:
    surface: str
    reading: str  # katakana reading from the analyzer ("" if unknown)


class Analyzer(Protocol):
    def tokens(self, text: str) -> list[Token]: ...


def segment_reading(tokens: list[Token]) -> str | None:
    out: list[str] = []
    for t in tokens:
        s = t.surface
        if _HIRA_WORD.match(s):
            out.append(s)
        elif is_katakana_word(s):
            out.append(katakana_reading(s))
        elif has_kanji(s) and _KANJI_KANA.match(s):
            r = kata_to_hira(t.reading)
            if not is_reading(r):
                return None
            out.append(r)
        else:
            return None
    return "".join(out)


class SudachiAnalyzer:
    def __init__(self) -> None:
        from sudachipy import Dictionary, SplitMode  # type: ignore[import-untyped]

        self._tok = Dictionary(dict="core").tokenizer(mode=SplitMode.C)

    def tokens(self, text: str) -> list[Token]:
        return [Token(m.surface(), m.reading_form()) for m in self._tok.tokenize(text)]


class UnidicAnalyzer:
    def __init__(self) -> None:
        import fugashi  # type: ignore[import-untyped]

        self._tagger = fugashi.Tagger()

    def tokens(self, text: str) -> list[Token]:
        return [Token(str(w.surface), str(w.feature.kana or "")) for w in self._tagger(text)]


class AgreedReader:
    def __init__(self, a: Analyzer, b: Analyzer) -> None:
        self.a = a
        self.b = b
        self._cache: dict[str, str | None] = {}

    @classmethod
    def default(cls) -> AgreedReader:
        return cls(SudachiAnalyzer(), UnidicAnalyzer())

    def reading(self, text: str) -> str | None:
        if text == "":
            return ""
        if text not in self._cache:
            ra = segment_reading(self.a.tokens(text))
            rb = segment_reading(self.b.tokens(text))
            self._cache[text] = ra if ra is not None and ra == rb else None
        return self._cache[text]
