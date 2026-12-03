"""``anco evaluate`` の出力を、ケースごとの候補リストに正規化する。

出力形式 (固定コミットの ``EvaluateCommand.swift``): ``{"items": [{"query", "outputs":
[{"text", "score"}], "max_rank", ...}], "stat": ..., "n_best": int}``。``items`` は入力と同じ順。
``outputs`` は、読みが入力全体と一致する候補 (完全一致変換) だけを、エンジンの順位のまま
``--config_n_best`` 件まで並べたもの。ここでは並べ替えも絞り込みもしない。

正規化した形式::

    {"engine": "anco@<commit>", "condition": str, "results": [{"id": str, "candidates": [str]}]}

評価指標は Rust 側 (kotoscope-bench) で計算する。:func:`summarize` は確認用の簡易集計。
"""

from __future__ import annotations

import re
from collections.abc import Iterable, Mapping, Sequence
from typing import Any

from kotoscope_tools.anco.cases import ManifestEntry

_SHA_RE = re.compile(r"^[0-9a-f]{40}$")


class AncoOutputError(ValueError):
    """anco の出力が入力 (manifest) と対応しない。"""


def normalize_results(
    anco_output: Mapping[str, Any],
    manifest: Sequence[ManifestEntry],
    *,
    commit: str,
    condition: str,
) -> dict[str, Any]:
    if not _SHA_RE.match(commit):
        raise ValueError(f"commit must be a full 40-char SHA, got {commit!r}")
    items = anco_output.get("items")
    if not isinstance(items, list):
        raise AncoOutputError("anco output has no 'items' list")
    if len(items) != len(manifest):
        raise AncoOutputError(
            f"item count mismatch: anco output has {len(items)}, manifest has {len(manifest)}"
        )
    results: list[dict[str, Any]] = []
    for entry, item in zip(manifest, items, strict=True):
        if item.get("query") != entry.query:
            raise AncoOutputError(
                f"case {entry.id!r}: query mismatch (manifest {entry.query!r}, "
                f"anco {item.get('query')!r})"
            )
        outputs = item.get("outputs") or []
        results.append({"id": entry.id, "candidates": [str(o["text"]) for o in outputs]})
    return {"engine": f"anco@{commit}", "condition": condition, "results": results}


def summarize(
    normalized: Mapping[str, Any],
    expected: Mapping[str, Sequence[str]],
    ks: Iterable[int] = (1, 5),
) -> dict[str, Any]:
    """確認用: 上位 k 件に許容解のどれかが入ったケース数 (完全一致)。"""
    ks = tuple(ks)
    counts = dict.fromkeys(ks, 0)
    results = normalized["results"]
    for r in results:
        answers = set(expected[r["id"]])
        for k in ks:
            if any(c in answers for c in r["candidates"][:k]):
                counts[k] += 1
    out: dict[str, Any] = {"condition": normalized["condition"], "n": len(results)}
    out.update({f"top{k}": counts[k] for k in ks})
    return out
