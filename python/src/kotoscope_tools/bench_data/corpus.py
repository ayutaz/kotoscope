"""Read the cached documents of one source repository."""

from __future__ import annotations

from pathlib import Path

from .config import RepoSource
from .text import Sentence, markdown_sentences


def doc_files(source: RepoSource, cache: Path) -> list[Path]:
    root = cache / source.name
    files: list[Path] = []
    for sp in source.sparse_paths:
        base = root / sp
        if not base.exists():
            continue
        for f in base.rglob("*"):
            if not f.is_file() or not f.name.endswith(source.include_suffixes):
                continue
            if source.exclude_suffixes and f.name.endswith(source.exclude_suffixes):
                continue
            files.append(f)
    return sorted(set(files), key=lambda p: p.relative_to(root).as_posix())


def load_sentences(source: RepoSource, cache: Path) -> list[Sentence]:
    root = cache / source.name
    out: list[Sentence] = []
    for f in doc_files(source, cache):
        rel = f.relative_to(root).as_posix()
        out.extend(markdown_sentences(f.read_text(encoding="utf-8", errors="replace"), rel))
    return out
