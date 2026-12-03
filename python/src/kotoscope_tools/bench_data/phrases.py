"""Cut a short phrase (term + a few Japanese words) out of an authored sentence.

The expected output is the original text of the phrase; the input is its kana
reading: the term part comes from the term gold readings, the Japanese parts from
``AgreedReader`` (two analyzers must agree). Windows never cross punctuation, ASCII,
digits or symbols, so every phrase is a contiguous substring of the sentence.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Protocol

from .morph import Analyzer
from .terms import Occurrence

_JA = re.compile(r"^[㐀-鿿豈-﫿々〆ぁ-ゖァ-ヺー]+$")
LEFT_MIN, LEFT_MAX = 2, 6
RIGHT_MIN, RIGHT_MAX = 4, 10
CONTEXT_MAX = 30


class Reader(Protocol):
    def reading(self, text: str) -> str | None: ...


@dataclass(frozen=True)
class Window:
    expected: str
    input: str
    left_context: str | None


def _left(text: str, seg: Analyzer) -> str:
    toks = [t.surface for t in seg.tokens(text)] if text else []
    out = ""
    for s in reversed(toks):
        if not _JA.match(s) or len(out) + len(s) > LEFT_MAX:
            break
        out = s + out
        if len(out) >= LEFT_MIN:
            break
    return out


def _right(text: str, seg: Analyzer) -> str:
    toks = [t.surface for t in seg.tokens(text)] if text else []
    out = ""
    for s in toks:
        if not _JA.match(s) or len(out) + len(s) > RIGHT_MAX:
            break
        out += s
        if len(out) >= RIGHT_MIN:
            break
    return out


def phrase_window(
    occ: Occurrence, seg: Analyzer, reader: Reader, term_reading: str
) -> Window | None:
    text = occ.sentence.text
    left = _left(text[: occ.start], seg)
    right = _right(text[occ.end :], seg)
    if len(right) < 2:
        return None
    lr = reader.reading(left)
    rr = reader.reading(right)
    if lr is None or rr is None:
        return None
    start = occ.start - len(left)
    ctx = text[max(0, start - CONTEXT_MAX) : start]
    return Window(
        expected=left + occ.surface + right,
        input=lr + term_reading + rr,
        left_context=ctx if ctx.strip() else None,
    )
