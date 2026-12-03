"""dev/test assignment and duplicate / leakage removal."""

from __future__ import annotations

import hashlib
from collections import defaultdict
from typing import Any

from .kana import normalize_text

DEV_FRACTION = 0.4
NEAR_JACCARD = 0.8


def _h(s: str) -> str:
    return hashlib.sha256(s.encode("utf-8")).hexdigest()


def project_splits(names: list[str]) -> dict[str, str]:
    """Sort projects by sha256(name); the first 40% (rounded) are dev, the rest test."""
    ordered = sorted(names, key=_h)
    n_dev = round(len(ordered) * DEV_FRACTION)
    return {n: ("dev" if i < n_dev else "test") for i, n in enumerate(ordered)}


def item_split(key: str) -> str:
    """Split for items without a project (general / external): sha256 bucket < 40 -> dev."""
    return "dev" if int(_h(key)[:8], 16) % 100 < DEV_FRACTION * 100 else "test"


def _grams(s: str) -> set[str]:
    return {s[i : i + 3] for i in range(len(s) - 2)} if len(s) >= 3 else {s}


def dedupe_and_unleak(cases: list[dict[str, Any]]) -> tuple[list[dict[str, Any]], dict[str, int]]:
    """Drop dev items that equal (after normalisation) or nearly equal (char-3gram
    Jaccard >= 0.8) a test item, then exact duplicates within a split."""
    test_norms: set[str] = set()
    index: dict[str, set[str]] = defaultdict(set)
    for c in cases:
        if c["split"] == "test":
            n = normalize_text(c["expected"][0])
            test_norms.add(n)
            for g in _grams(n):
                index[g].add(n)

    def near(n: str) -> bool:
        mine = _grams(n)
        cands: set[str] = set()
        for g in mine:
            cands |= index.get(g, set())
        for t in cands:
            other = _grams(t)
            if len(mine & other) / len(mine | other) >= NEAR_JACCARD:
                return True
        return False

    report = {"duplicate": 0, "leak_exact": 0, "leak_near": 0}
    seen: set[tuple[str, str, str, str]] = set()
    kept: list[dict[str, Any]] = []
    for c in cases:
        n = normalize_text(c["expected"][0])
        if c["split"] == "dev" and n in test_norms:
            report["leak_exact"] += 1
            continue
        if c["split"] == "dev" and near(n):
            report["leak_near"] += 1
            continue
        key = (c["split"], c["category"], c["input"], n)
        if key in seen:
            report["duplicate"] += 1
            continue
        seen.add(key)
        kept.append(c)
    return kept, report
