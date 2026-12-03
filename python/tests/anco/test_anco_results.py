"""anco evaluate の出力 → 正規化 JSON のテスト。"""

from __future__ import annotations

from typing import Any

import pytest

from kotoscope_tools.anco.cases import ManifestEntry
from kotoscope_tools.anco.results import (
    AncoOutputError,
    normalize_results,
    summarize,
)

COMMIT = "6da817432df43103904332a237a424a1ff015d14"


def _anco_item(query: str, *texts: str) -> dict[str, Any]:
    return {
        "query": query,
        "answers": [],
        "outputs": [{"text": t, "score": -10.0 - i} for i, t in enumerate(texts)],
        "left_context": "",
        "right_context": "",
        "entropy": 0.0,
        "max_rank": -1,
    }


def _manifest(*pairs: tuple[str, str]) -> list[ManifestEntry]:
    return [
        ManifestEntry(id=i, query=q, dictionary_project=None, dictionary_size=0) for i, q in pairs
    ]


class TestNormalize:
    def test_candidates_are_kept_in_engine_order(self) -> None:
        output = {"items": [_anco_item("あ", "亜", "阿", "あ"), _anco_item("い", "胃")]}
        got = normalize_results(
            output, _manifest(("c1", "あ"), ("c2", "い")), commit=COMMIT, condition="baseline"
        )
        assert got == {
            "engine": f"anco@{COMMIT}",
            "condition": "baseline",
            "results": [
                {"id": "c1", "candidates": ["亜", "阿", "あ"]},
                {"id": "c2", "candidates": ["胃"]},
            ],
        }

    def test_empty_outputs_give_empty_candidates(self) -> None:
        got = normalize_results(
            {"items": [_anco_item("あ")]},
            _manifest(("c1", "あ")),
            commit=COMMIT,
            condition="kotoscope",
        )
        assert got["results"] == [{"id": "c1", "candidates": []}]

    def test_count_mismatch_is_an_error(self) -> None:
        with pytest.raises(AncoOutputError, match="count"):
            normalize_results(
                {"items": [_anco_item("あ")]},
                _manifest(("c1", "あ"), ("c2", "い")),
                commit=COMMIT,
                condition="baseline",
            )

    def test_query_mismatch_is_an_error(self) -> None:
        with pytest.raises(AncoOutputError, match="c1"):
            normalize_results(
                {"items": [_anco_item("う", "宇")]},
                _manifest(("c1", "あ")),
                commit=COMMIT,
                condition="baseline",
            )

    def test_missing_items_is_an_error(self) -> None:
        with pytest.raises(AncoOutputError, match="items"):
            normalize_results({}, _manifest(), commit=COMMIT, condition="baseline")

    def test_commit_must_look_like_a_sha(self) -> None:
        with pytest.raises(ValueError, match="commit"):
            normalize_results({"items": []}, [], commit="main", condition="baseline")


class TestSummarize:
    def test_top_k_counts(self) -> None:
        normalized = {
            "engine": f"anco@{COMMIT}",
            "condition": "baseline",
            "results": [
                {"id": "c1", "candidates": ["亜", "阿"]},
                {"id": "c2", "candidates": ["x", "胃"]},
                {"id": "c3", "candidates": []},
            ],
        }
        expected = {"c1": ("亜",), "c2": ("胃", "井"), "c3": ("宇",)}
        s = summarize(normalized, expected, ks=(1, 2))
        assert s == {"condition": "baseline", "n": 3, "top1": 1, "top2": 2}

    def test_unknown_id_is_an_error(self) -> None:
        normalized = {"engine": "e", "condition": "c", "results": [{"id": "zz", "candidates": []}]}
        with pytest.raises(KeyError):
            summarize(normalized, {}, ks=(1,))
