# ruff: noqa: RUF001, RUF002
"""Rule-based term candidates written by people in Japanese documents.

These rules are deliberately simple and independent of KotoScope's own term
extractor (``crates/kotoscope-context``), so that the gold set does not inherit
its biases.

Candidates (outside fenced code):

* ``katakana``: a maximal run of katakana / ``ー`` / ``・`` with at least 3 kana.
* ``latin`` / ``acronym``: 1-3 ASCII words separated by single spaces, outside
  inline code. Runs of more than 3 words are treated as English prose and skipped,
  as are spans containing English function words.
* ``code``: an inline-code span (````x````) holding 1-2 identifier-like tokens
  with at most one ``/`` (no flags such as ``--force``, no long paths).

Selection per project (``select_terms``): at least 3 occurrences in at least 2
files, and appearing in no more than half of all projects (otherwise it is general
vocabulary such as ファイル / データ for this corpus); capped per kind by frequency.
"""

from __future__ import annotations

import difflib
import re
from collections import Counter, defaultdict
from dataclasses import dataclass

from .kana import is_katakana_word, is_reading, katakana_reading
from .text import Sentence

STOPWORDS = frozenset(
    [
        "a",
        "an",
        "the",
        "of",
        "to",
        "in",
        "on",
        "at",
        "by",
        "for",
        "with",
        "from",
        "as",
        "is",
        "are",
        "was",
        "were",
        "be",
        "been",
        "it",
        "its",
        "this",
        "that",
        "these",
        "those",
        "and",
        "or",
        "but",
        "not",
        "no",
        "if",
        "then",
        "else",
        "so",
        "we",
        "you",
        "he",
        "she",
        "they",
        "i",
        "my",
        "your",
        "our",
        "can",
        "will",
        "do",
        "does",
        "did",
        "has",
        "have",
        "had",
        "which",
        "what",
        "when",
        "where",
        "who",
        "how",
        "all",
        "any",
    ]
)

_KATA_RUN = re.compile(r"[ァ-ヺー・]+")
_WORD = re.compile(r"[A-Za-z][A-Za-z0-9]*(?:[.\-+#'][A-Za-z0-9]+)*[+#]*")
_CODE_TOKEN = re.compile(r"^[A-Za-z_$@][A-Za-z0-9_$.@:\-]*(?:\(\))?$")
_ACRONYM = re.compile(r"^[A-Z][A-Z0-9]{1,5}s?$")
_VERSION = re.compile(r"^v\d")
_LATIN_GROUP = r"[A-Za-z][A-Za-z0-9.\-+#']*(?: [A-Za-z][A-Za-z0-9.\-+#']*){0,2}"
_KATA_GROUP = r"[ァ-ヺ][ァ-ヺー・]*"
_PAREN_LK = re.compile(rf"({_LATIN_GROUP})\s?[（(]\s?({_KATA_GROUP})\s?[）)]")
_PAREN_KL = re.compile(rf"({_KATA_GROUP})\s?[（(]\s?({_LATIN_GROUP})\s?[）)]")

KIND_ORDER = ("code", "acronym", "latin", "katakana")


@dataclass(frozen=True)
class Occurrence:
    surface: str
    kind: str
    start: int
    end: int
    sentence: Sentence


@dataclass(frozen=True)
class ParenReading:
    surface: str
    reading: str
    evidence: str


@dataclass(frozen=True)
class TermStats:
    surface: str
    kind: str
    count: int
    files: int
    spread: int
    examples: tuple[Occurrence, ...]


def classify_kind(surface: str, in_code: bool) -> str:
    if in_code:
        return "code"
    if is_katakana_word(surface):
        return "katakana"
    if _ACRONYM.match(surface) and sum(c.isupper() for c in surface) >= 2:
        return "acronym"
    return "latin"


def _inside(i: int, spans: tuple[tuple[int, int], ...]) -> bool:
    return any(a <= i < b for a, b in spans)


def _ok_word(w: str) -> bool:
    letters = sum(c.isalpha() for c in w)
    return letters >= 2 and not _VERSION.match(w) and w.lower() not in STOPWORDS


def _code_ok(body: str) -> bool:
    if not 2 <= len(body) <= 40 or body.count("/") > 1:
        return False
    toks = body.split(" ")
    if len(toks) > 2:
        return False
    return all(
        _CODE_TOKEN.match(t) and not t.startswith("-") and sum(c.isalpha() for c in t) >= 2
        for t in toks
    )


def find_occurrences(s: Sentence) -> list[Occurrence]:
    text = s.text
    out: list[Occurrence] = []
    for a, b in s.code_spans:
        body = text[a:b]
        if _code_ok(body):
            out.append(Occurrence(body, "code", a, b, s))
    for m in _KATA_RUN.finditer(text):
        if _inside(m.start(), s.code_spans):
            continue
        raw = m.group()
        lead = len(raw) - len(raw.lstrip("・ー"))
        word = raw.strip("・").lstrip("ー")
        if not word or not is_katakana_word(word):
            continue
        if len(word.replace("・", "")) < 3:
            continue
        start = m.start() + lead
        out.append(Occurrence(word, "katakana", start, start + len(word), s))
    # latin spans: consecutive words separated by exactly one space
    words = [m for m in _WORD.finditer(text) if not _inside(m.start(), s.code_spans)]
    group: list[re.Match[str]] = []
    for nxt in [*words, None]:
        if nxt is not None and group and text[group[-1].end() : nxt.start()] == " ":
            group.append(nxt)
            continue
        if group:
            out.extend(_latin_from_group(group, s))
        group = [nxt] if nxt is not None else []
    return out


def _latin_from_group(group: list[re.Match[str]], s: Sentence) -> list[Occurrence]:
    if len(group) > 3:
        return []
    ws = [g.group() for g in group]
    if not all(_ok_word(w) for w in ws):
        return []
    start, end = group[0].start(), group[-1].end()
    # the span must not continue into more ASCII (e.g. "v1.2" tails, URLs)
    tail = s.text[end : end + 1]
    if tail and tail.isascii() and (tail.isalnum() or tail in "._/-"):
        return []
    surface = s.text[start:end]
    return [Occurrence(surface, classify_kind(surface, False), start, end, s)]


def _plausible(latin: str, reading: str) -> bool:
    letters = sum(c.isalpha() for c in latin)
    if letters < 2:
        return False
    upper = latin.replace(" ", "").isupper()
    hi = 4 * letters if upper else 1.6 * letters + 2
    return 0.3 * letters <= len(reading) <= hi


_KANA_CLASS: dict[str, str] = {}
for _chars, _cls in (
    ("かきくけこ", "k"),
    ("がぎぐげご", "g"),
    ("さすせそしざずぜぞじちぢづ", "s"),
    ("たてとつ", "t"),
    ("だでど", "d"),
    ("なにぬねのん", "n"),
    ("はひへほ", "h"),
    ("ふ", "f"),
    ("ばびぶべぼゔ", "b"),
    ("ぱぴぷぺぽ", "p"),
    ("まみむめも", "m"),
    ("らりるれろ", "r"),
):
    for _c in _chars:
        _KANA_CLASS[_c] = _cls
_LATIN_DIGRAPH = {"ph": "f", "th": "s", "sh": "s", "ch": "s", "ck": "k", "gh": "", "qu": "k"}
_LATIN_CLASS = {"x": "ks", "q": "k", "v": "b", "l": "r", "j": "s", "z": "s", "w": "", "y": ""}


def _collapse(seq: str) -> str:
    out: list[str] = []
    for c in seq:
        if not out or out[-1] != c:
            out.append(c)
    return "".join(out)


def kana_skeleton(reading: str) -> str:
    head = "V" if reading[:1] in "あいうえおぁぃぅぇぉ" else ""
    return head + _collapse("".join(_KANA_CLASS.get(c, "") for c in reading))


def latin_skeleton(latin: str) -> str:
    w = "".join(c for c in latin.lower() if "a" <= c <= "z")
    out: list[str] = ["V"] if w[:1] in ("a", "e", "i", "o", "u") else []
    i = 0
    while i < len(w):
        if w[i : i + 3] in ("tio", "tia"):
            out.append("s")
            i += 2
            continue
        two = w[i : i + 2]
        if two in _LATIN_DIGRAPH:
            out.append(_LATIN_DIGRAPH[two])
            i += 2
            continue
        c = w[i]
        if c in "aeiou":
            pass
        elif c == "c":
            out.append("s" if w[i + 1 : i + 2] in ("e", "i", "y") else "k")
        else:
            out.append(_LATIN_CLASS.get(c, c))
        i += 1
    return _collapse("".join(out))


def sounds_alike(latin: str, reading: str, threshold: float = 0.8) -> bool:
    """Crude consonant-skeleton test: is ``reading`` a transliteration of ``latin``?"""
    a, b = latin_skeleton(latin), kana_skeleton(reading)
    if not a or not b or a[0] != b[0]:
        return False
    return difflib.SequenceMatcher(None, a, b).ratio() >= threshold


def paren_readings(s: Sentence) -> list[ParenReading]:
    """Readings written by the authors: ``Kubernetes（クバネティス）`` / ``サービス（Service）``.

    The katakana must sound like the Latin form (``sounds_alike``), which rejects
    translations and expansions such as ``CRI（コンテナランタイムインターフェース）``.
    Leading words of a Latin span may be dropped (``SSR hydration（ハイドレーション）``).
    """
    out: list[ParenReading] = []
    for pat, latin_first in ((_PAREN_LK, True), (_PAREN_KL, False)):
        for m in pat.finditer(s.text):
            latin, kana = (m.group(1), m.group(2)) if latin_first else (m.group(2), m.group(1))
            reading = katakana_reading(kana)
            if not is_reading(reading):
                continue
            words = latin.strip().split(" ")
            starts = range(len(words)) if latin_first else range(1)
            for k in starts:
                cand = " ".join(words[k:])
                if cand.lower() in STOPWORDS or not _plausible(cand, reading):
                    continue
                if sounds_alike(cand, reading):
                    out.append(ParenReading(cand, reading, f"{s.path}:{s.line}: {m.group(0)}"))
                    break
    return out


def collect_stats(
    per_project: dict[str, list[Occurrence]],
) -> dict[str, dict[str, TermStats]]:
    projects_of: dict[str, set[str]] = defaultdict(set)
    for proj, occs in per_project.items():
        for o in occs:
            projects_of[o.surface].add(proj)
    result: dict[str, dict[str, TermStats]] = {}
    for proj, occs in per_project.items():
        by_surface: dict[str, list[Occurrence]] = defaultdict(list)
        for o in occs:
            by_surface[o.surface].append(o)
        stats: dict[str, TermStats] = {}
        for surface, lst in by_surface.items():
            kinds = Counter(o.kind for o in lst)
            kind = sorted(kinds, key=lambda k: (-kinds[k], KIND_ORDER.index(k)))[0]
            ordered = sorted(lst, key=lambda o: (o.sentence.path, o.sentence.line, o.start))
            stats[surface] = TermStats(
                surface=surface,
                kind=kind,
                count=len(lst),
                files=len({o.sentence.path for o in lst}),
                spread=len(projects_of[surface]),
                examples=tuple(ordered[:3]),
            )
        result[proj] = stats
    return result


MIN_COUNT = 3
MIN_FILES = 2


def is_generic(t: TermStats, n_projects: int) -> bool:
    return t.spread > n_projects / 2


def select_terms(
    stats: dict[str, TermStats], n_projects: int, max_per_kind: int
) -> list[TermStats]:
    eligible = [
        t
        for t in stats.values()
        if t.count >= MIN_COUNT and t.files >= MIN_FILES and not is_generic(t, n_projects)
    ]
    chosen: list[TermStats] = []
    for kind in KIND_ORDER:
        group = sorted((t for t in eligible if t.kind == kind), key=lambda t: (-t.count, t.surface))
        chosen.extend(group[:max_per_kind])
    return chosen
