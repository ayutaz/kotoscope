# ruff: noqa: RUF001
"""Markdown / MDX / Hugo documents -> plain Japanese sentences.

Only the text a reader sees is kept. Anything that is removed without a visible
replacement (URLs, shortcodes, MDX expressions) is replaced by ``BOUNDARY`` so that
no phrase is ever built across a gap that does not exist in the rendered text.
"""

from __future__ import annotations

import html
import re
from dataclasses import dataclass

from .kana import has_hiragana

BOUNDARY = "\x00"
Spans = tuple[tuple[int, int], ...]


@dataclass(frozen=True)
class Sentence:
    path: str
    line: int
    text: str
    code_spans: Spans


_INLINE = re.compile(
    r"(?P<code>(?P<ticks>`+)(?P<codebody>.+?)(?P=ticks))"
    r"|(?P<image>!\[[^\]]*\]\([^)]*\))"
    r"|(?P<link>\[(?P<linktext>[^\]]*)\]\([^)]*\))"
    r"|(?P<reflink>\[(?P<reftext>[^\]]+)\]\[[^\]]*\])"
    r"|(?P<gloss>\{\{[<%]\s*glossary_tooltip[^}]*?text=\"(?P<glosstext>[^\"]*)\"[^}]*?[>%]\}\})"
    r"|(?P<shortcode>\{\{.*?\}\})"
    r"|(?P<expr>\{[^{}]*\})"
    r"|(?P<url>https?://[\x21-\x7e]+)"
    r"|(?P<comment><!--.*?-->)"
    r"|(?P<tag></?[A-Za-z][^<>]*>)"
    r"|(?P<emph>\*\*|__|~~|\*)"
    r"|(?P<escape>\\(?P<escaped>[\\`*_{}\[\]()#+\-.!<>|~]))"
)


def plain_inline(text: str) -> tuple[str, Spans]:
    """Strip inline Markdown; return the visible text and inline-code spans."""
    out: list[str] = []
    spans: list[tuple[int, int]] = []
    pos = 0
    length = 0

    def emit(s: str) -> None:
        nonlocal length
        out.append(s)
        length += len(s)

    for m in _INLINE.finditer(text):
        emit(html.unescape(text[pos : m.start()]))
        pos = m.end()
        kind = m.lastgroup
        if m.group("code") is not None:
            body = m.group("codebody").strip()
            spans.append((length, length + len(body)))
            emit(body)
        elif m.group("link") is not None or m.group("reflink") is not None:
            inner = m.group("linktext") if m.group("link") is not None else m.group("reftext")
            sub, sub_spans = plain_inline(inner)
            spans.extend((a + length, b + length) for a, b in sub_spans)
            emit(sub)
        elif m.group("gloss") is not None:
            emit(m.group("glosstext"))
        elif m.group("escape") is not None:
            emit(m.group("escaped"))
        elif kind in ("shortcode", "expr", "url", "comment"):
            emit(BOUNDARY)
        # image, tag, emph: dropped without a boundary
    emit(html.unescape(text[pos:]))
    return "".join(out), tuple(spans)


_FENCE = re.compile(r"^\s*(```|~~~)")
_HEADING = re.compile(r"^\s{0,3}#{1,6}\s+")
_LIST = re.compile(r"^\s*(?:[-*+]|\d+[.)])\s+")
_QUOTE = re.compile(r"^\s*(?:>\s?)+")
_TAG_ONLY = re.compile(r"^\s*(?:</?[A-Za-z][^<>]*>\s*)+$")
_SCRIPT_OPEN = re.compile(r"^\s*<(script|style)\b", re.I)
_SCRIPT_CLOSE = re.compile(r"</(script|style)>", re.I)
_MDX_STMT = re.compile(r"^\s*(import|export)\s")
_OPEN_TAG = re.compile(r"^\s*<[A-Za-z][\w.:-]*(?:\s|$)")
_CALLOUT = re.compile(r"^[A-Z]{3,}:\s+")
_SENT_END = "。！？!?"


def _logical_lines(doc: str) -> list[tuple[int, str | None]]:
    """Yield (line_no, content) with ``None`` marking a paragraph break."""
    lines = doc.split("\n")
    i = 0
    out: list[tuple[int, str | None]] = []
    if lines and lines[0].strip() == "---":
        for j in range(1, len(lines)):
            if lines[j].strip() == "---":
                i = j + 1
                break
    in_fence: str | None = None
    in_comment = False
    in_script = False
    in_tag = False
    for idx in range(i, len(lines)):
        no = idx + 1
        line = lines[idx]
        if in_tag:
            if ">" in line:
                in_tag = False
            continue
        if in_fence is not None:
            if line.strip().startswith(in_fence):
                in_fence = None
            continue
        if in_comment:
            if "-->" in line:
                in_comment = False
                line = line.split("-->", 1)[1]
            else:
                continue
        if in_script:
            if _SCRIPT_CLOSE.search(line):
                in_script = False
            continue
        fence = _FENCE.match(line)
        if fence:
            in_fence = fence.group(1)
            out.append((no, None))
            continue
        line = re.sub(r"<!--.*?-->", BOUNDARY, line)
        if "<!--" in line:
            line = line.split("<!--", 1)[0]
            in_comment = True
        if _SCRIPT_OPEN.match(line) and not _SCRIPT_CLOSE.search(line):
            in_script = True
            out.append((no, None))
            continue
        if _OPEN_TAG.match(line) and ">" not in line:
            in_tag = True
            out.append((no, None))
            continue
        stripped = line.strip()
        if (
            not stripped
            or stripped.startswith(("|", ":::"))
            or _TAG_ONLY.match(line)
            or _MDX_STMT.match(line)
        ):
            out.append((no, None))
            continue
        if _HEADING.match(line):
            out.append((no, None))
            out.append((no, _HEADING.sub("", line)))
            out.append((no, None))
            continue
        if _LIST.match(line):
            out.append((no, None))
            line = _LIST.sub("", line)
        line = _CALLOUT.sub("", _QUOTE.sub("", line).strip())
        out.append((no, line.strip()))
    return out


def _paragraphs(doc: str) -> list[list[tuple[int, str]]]:
    paras: list[list[tuple[int, str]]] = []
    cur: list[tuple[int, str]] = []
    for no, content in _logical_lines(doc):
        if content is None:
            if cur:
                paras.append(cur)
            cur = []
        else:
            cur.append((no, content))
    if cur:
        paras.append(cur)
    return paras


def _needs_space(left: str, right: str) -> bool:
    return bool(left) and bool(right) and left[-1].isascii() and right[0].isascii()


def markdown_sentences(doc: str, path: str) -> list[Sentence]:
    sentences: list[Sentence] = []
    for para in _paragraphs(doc):
        text = ""
        spans: list[tuple[int, int]] = []
        line_at: list[int] = []
        for no, raw in para:
            plain, sp = plain_inline(raw)
            if _needs_space(text, plain):
                text += " "
                line_at.append(no)
            base = len(text)
            spans.extend((a + base, b + base) for a, b in sp)
            text += plain
            line_at.extend([no] * len(plain))
        sentences.extend(_split(text, tuple(spans), line_at, path))
    return sentences


def _split(text: str, spans: Spans, line_at: list[int], path: str) -> list[Sentence]:
    out: list[Sentence] = []
    start = 0
    n = len(text)
    i = 0
    while i <= n:
        at_end = i == n
        ch = text[i] if not at_end else ""
        cut: int | None = None
        nxt = i
        if at_end or ch == BOUNDARY:
            cut, nxt = i, i + 1
        elif ch in _SENT_END and not _inside(i, spans):
            j = i + 1
            while j < n and text[j] in _SENT_END + "」』）)":
                j += 1
            cut, nxt = j, j
        if cut is not None:
            seg = text[start:cut]
            lead = len(seg) - len(seg.lstrip())
            body = seg.strip()
            if body and has_hiragana(body) and BOUNDARY not in body:
                s0 = start + lead
                local = tuple((a - s0, b - s0) for a, b in spans if a >= s0 and b <= s0 + len(body))
                out.append(Sentence(path, line_at[s0], body, local))
            start = nxt
            i = nxt
            continue
        i += 1
    return out


def _inside(i: int, spans: Spans) -> bool:
    return any(a <= i < b for a, b in spans)
