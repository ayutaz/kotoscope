# ruff: noqa: RUF001
"""Automatic quality checks for the released files (also run from pytest)."""

from __future__ import annotations

import re
from collections import defaultdict
from pathlib import Path
from typing import Any

from .kana import has_kanji, is_reading, normalize_text
from .text import Sentence, markdown_sentences

TERM_KEYS = {"id", "project", "split", "surface", "readings", "kind", "evidence", "annotation"}
CASE_KEYS = {
    "id",
    "category",
    "project",
    "split",
    "input",
    "left_context",
    "expected",
    "annotation",
    "source",
}
CATEGORIES = {
    "general",
    "engineer",
    "code_mixed",
    "marketing",
    "bizdev",
    "project_terms",
    "ja_en_mixed",
}
TERM_KINDS = {
    "project",
    "type",
    "function",
    "module",
    "library",
    "tech_term",
    "file_path",
    "command",
    "product",
    "organization",
    "brand",
    "person",
    "business_term",
    "abbreviation",
    "identifier",
    "other",
}
TERM_ANNOTATIONS = {"derived", "silver-llm", "cross-checked"}
SPLITS = {"dev", "test"}
MAX_READING = 40
MAX_INPUT = 120
MAX_EXPECTED = 80
MAX_EXPECTED_EXTERNAL = 160
_KATAKANA = re.compile(r"[ァ-ヺ]")
_LATIN = re.compile(r"[A-Za-zＡ-Ｚａ-ｚ]")


def validate_term(row: dict[str, Any]) -> list[str]:
    e: list[str] = []
    rid = row.get("id")
    if set(row) != TERM_KEYS:
        return [f"{rid}: keys {sorted(row)}"]
    if not isinstance(rid, str) or not rid:
        e.append(f"{rid}: id")
    if not isinstance(row["project"], str) or not row["project"]:
        e.append(f"{rid}: project")
    if row["split"] not in SPLITS:
        e.append(f"{rid}: split {row['split']}")
    if not isinstance(row["surface"], str) or not row["surface"].strip():
        e.append(f"{rid}: empty surface")
    rs = row["readings"]
    if not isinstance(rs, list) or not rs:
        e.append(f"{rid}: no readings")
    else:
        for r in rs:
            if not isinstance(r, str) or not is_reading(r):
                e.append(f"{rid}: reading not hiragana: {r!r}")
            elif len(r) > MAX_READING:
                e.append(f"{rid}: reading too long: {r!r}")
        if len(set(rs)) != len(rs):
            e.append(f"{rid}: duplicate readings")
    if row["kind"] is not None and row["kind"] not in TERM_KINDS:
        e.append(f"{rid}: kind")
    ev = row["evidence"]
    if not isinstance(ev, list) or not ev or not all(isinstance(x, str) and x for x in ev):
        e.append(f"{rid}: evidence")
    if row["annotation"] not in TERM_ANNOTATIONS:
        e.append(f"{rid}: annotation {row['annotation']}")
    return e


def validate_case(row: dict[str, Any], external: bool = False) -> list[str]:
    e: list[str] = []
    rid = row.get("id")
    if set(row) != CASE_KEYS:
        return [f"{rid}: keys {sorted(row)}"]
    if not isinstance(rid, str) or not rid:
        e.append(f"{rid}: id")
    if row["category"] not in CATEGORIES:
        e.append(f"{rid}: category {row['category']}")
    if row["project"] is not None and not isinstance(row["project"], str):
        e.append(f"{rid}: project")
    if row["split"] not in SPLITS:
        e.append(f"{rid}: split")
    inp = row["input"]
    if not isinstance(inp, str) or not inp:
        e.append(f"{rid}: empty input")
    else:
        if external:
            if has_kanji(inp) or _KATAKANA.search(inp) or _LATIN.search(inp):
                e.append(f"{rid}: input has kanji/katakana/latin: {inp!r}")
        elif not is_reading(inp):
            e.append(f"{rid}: input not hiragana: {inp!r}")
        if len(inp) > MAX_INPUT:
            e.append(f"{rid}: input too long")
    lc = row["left_context"]
    if lc is not None and (not isinstance(lc, str) or not lc):
        e.append(f"{rid}: left_context")
    exp = row["expected"]
    limit = MAX_EXPECTED_EXTERNAL if external else MAX_EXPECTED
    if not isinstance(exp, list) or not exp:
        e.append(f"{rid}: no expected")
    elif not all(isinstance(x, str) and x.strip() and len(x) <= limit for x in exp):
        e.append(f"{rid}: bad expected {exp!r}")
    for k in ("annotation", "source"):
        if not isinstance(row[k], str) or not row[k]:
            e.append(f"{rid}: {k}")
    return e


def check_dataset(terms: list[dict[str, Any]], cases: list[dict[str, Any]]) -> list[str]:
    errs: list[str] = []
    for rows in (terms, cases):
        seen: set[str] = set()
        for r in rows:
            if r["id"] in seen:
                errs.append(f"duplicate id {r['id']}")
            seen.add(r["id"])
    proj_splits: dict[str, set[str]] = defaultdict(set)
    for r in [*terms, *cases]:
        if r.get("project"):
            proj_splits[r["project"]].add(r["split"])
    errs.extend(f"project {p} in both splits" for p, s in proj_splits.items() if len(s) > 1)
    keys: set[tuple[str, str, str, str]] = set()
    norms: dict[str, set[str]] = defaultdict(set)
    for c in cases:
        n = normalize_text(c["expected"][0])
        k = (c["split"], c["category"], c["input"], n)
        if k in keys:
            errs.append(f"duplicate case {c['id']}")
        keys.add(k)
        norms[n].add(c["split"])
    errs.extend(f"dev/test leak: {n}" for n, s in norms.items() if len(s) > 1)
    term_keys: set[tuple[str, str]] = set()
    for t in terms:
        tk = (t["project"], t["surface"])
        if tk in term_keys:
            errs.append(f"duplicate term {tk}")
        term_keys.add(tk)
    return errs


_SOURCE = re.compile(r"^(?P<repo>[^@]+)@(?P<commit>[0-9a-f]{12}):(?P<path>[^#]+)#L(?P<line>\d+)$")


def check_expected_in_sources(
    cases: list[dict[str, Any]], lock: dict[str, dict[str, Any]], cache: Path
) -> list[str]:
    """Every document-derived case must appear verbatim in a sentence of the pinned file
    that starts at the recorded line (left_context must directly precede it)."""
    by_repo = {(e["repo"], e["commit"][:12]): name for name, e in lock.items()}
    sentences: dict[tuple[str, str], list[Sentence]] = {}
    errs: list[str] = []
    for c in cases:
        m = _SOURCE.match(c["source"])
        if m is None or c["annotation"] in ("synthetic-template", "source-gold"):
            continue
        name = by_repo.get((m["repo"], m["commit"]))
        if name is None:
            errs.append(f"{c['id']}: source commit not in lock: {c['source']}")
            continue
        key = (name, m["path"])
        if key not in sentences:
            f = cache / name / m["path"]
            text = f.read_text(encoding="utf-8", errors="replace") if f.exists() else ""
            sentences[key] = markdown_sentences(text, m["path"])
        line = int(m["line"])
        exp = c["expected"][0]
        lc = c["left_context"] or ""
        if not any(s.line == line and (lc + exp) in s.text for s in sentences[key]):
            errs.append(f"{c['id']}: expected not found in {c['source']}")
    return errs
