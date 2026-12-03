# ruff: noqa: RUF002
"""Combine independent reading sources into the gold readings of one term.

* ``derived``: katakana terms read as written, or a katakana gloss the authors wrote
  next to the Latin form (``Kubernetes（クバネティス）``).
* ``silver-llm``: readings given by an LLM annotator that never saw KotoScope's code
  or data, and that no second source confirms.
* ``cross-checked``: two independent sources agree on at least one reading
  (document gloss = LLM, or LLM = katakana label of a Wikidata item).

Wikidata labels are only used to confirm; they never add a reading on their own.
"""

from __future__ import annotations

from dataclasses import dataclass

from .kana import is_reading, katakana_reading


@dataclass(frozen=True)
class Resolved:
    readings: list[str]
    annotation: str


def _uniq(xs: list[str]) -> list[str]:
    return [x for x in dict.fromkeys(xs) if is_reading(x)]


def resolve_readings(
    surface: str,
    kind: str,
    derived: list[str],
    llm: list[str] | None,
    wikidata: list[str],
) -> Resolved | None:
    if kind == "katakana":
        r = katakana_reading(surface)
        return Resolved([r], "derived") if is_reading(r) else None
    llm_set = set(llm or [])
    if derived:
        derived_u = _uniq(derived)
        agreed = [d for d in derived_u if d in llm_set]
        if agreed:
            rest = [d for d in derived_u if d not in agreed]
            return Resolved(_uniq(agreed + rest + list(llm or [])), "cross-checked")
        return Resolved(_uniq(derived_u + list(llm or [])), "derived")
    if not llm:
        return None
    readings = _uniq(llm)
    if not readings:
        return None
    wd = set(wikidata)
    agreed = [r for r in readings if r in wd]
    if agreed:
        return Resolved(_uniq(agreed + readings), "cross-checked")
    return Resolved(readings, "silver-llm")
