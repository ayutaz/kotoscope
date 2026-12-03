"""Stage 1 (offline): sentences, term statistics and term selection per project."""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path

from .config import PROJECTS, Project
from .corpus import load_sentences
from .terms import (
    KIND_ORDER,
    MIN_COUNT,
    MIN_FILES,
    Occurrence,
    ParenReading,
    TermStats,
    collect_stats,
    find_occurrences,
    is_generic,
    paren_readings,
)
from .text import Sentence

# Per project and kind, the most frequent eligible terms are kept (ties: by surface).
CAPS: dict[str, int] = {"katakana": 80, "latin": 60, "acronym": 20, "code": 40}


@dataclass
class ProjectData:
    name: str
    sentences: list[Sentence]
    occurrences: list[Occurrence]
    stats: dict[str, TermStats]
    selected: list[TermStats]
    parens: list[ParenReading]


def select_capped(
    stats: Mapping[str, TermStats], n_projects: int, caps: Mapping[str, int] = CAPS
) -> list[TermStats]:
    eligible = [
        t
        for t in stats.values()
        if t.count >= MIN_COUNT and t.files >= MIN_FILES and not is_generic(t, n_projects)
    ]
    out: list[TermStats] = []
    for kind in KIND_ORDER:
        group = sorted((t for t in eligible if t.kind == kind), key=lambda t: (-t.count, t.surface))
        out.extend(group[: caps.get(kind, 0)])
    return out


def analyze(cache: Path, projects: tuple[Project, ...] = PROJECTS) -> dict[str, ProjectData]:
    sents = {p.name: load_sentences(p.docs, cache) for p in projects}
    occs = {n: [o for s in ss for o in find_occurrences(s)] for n, ss in sents.items()}
    stats = collect_stats(occs)
    n = len(projects)
    return {
        p.name: ProjectData(
            name=p.name,
            sentences=sents[p.name],
            occurrences=occs[p.name],
            stats=stats[p.name],
            selected=select_capped(stats[p.name], n),
            parens=[r for s in sents[p.name] for r in paren_readings(s)],
        )
        for p in projects
    }


def generic_surfaces(
    stats: Mapping[str, Mapping[str, TermStats]], n_projects: int
) -> dict[str, str]:
    """Frequent non-katakana terms shared by more than half of the projects."""
    out: dict[str, str] = {}
    for per in stats.values():
        for t in per.values():
            if (
                t.kind != "katakana"
                and t.count >= MIN_COUNT
                and t.files >= MIN_FILES
                and is_generic(t, n_projects)
            ):
                out.setdefault(t.surface, t.kind)
    return out


def llm_request_surfaces(
    selected: Mapping[str, list[TermStats]],
    stats: Mapping[str, Mapping[str, TermStats]],
    n_projects: int,
) -> list[tuple[str, str]]:
    """Surfaces whose readings cannot be derived from kana and need annotation."""
    want: dict[str, str] = {}
    for terms in selected.values():
        for t in terms:
            if t.kind != "katakana":
                want.setdefault(t.surface, t.kind)
    for surface, kind in generic_surfaces(stats, n_projects).items():
        want.setdefault(surface, kind)
    return sorted(want.items())
