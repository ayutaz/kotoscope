"""ビルド済みの anco を実際に動かす結合テスト (``pytest -m anco`` で明示実行)。"""

from __future__ import annotations

import json
import subprocess
from pathlib import Path
from typing import Any

import pytest

from kotoscope_tools.anco.cases import ConversionCase, build_evaluate_input
from kotoscope_tools.anco.dictionary import UserDictItem
from kotoscope_tools.anco.results import normalize_results

pytestmark = pytest.mark.anco

CACHE = Path(__file__).resolve().parents[4] / "benchmarks" / "azookey" / ".cache"
ANCO = CACHE / "anco"
COMMIT = (CACHE / "anco.commit").read_text().strip() if (CACHE / "anco.commit").exists() else ""


def _evaluate(items: list[dict[str, Any]], tmp_path: Path, name: str) -> dict[str, Any]:
    src = tmp_path / f"{name}.json"
    src.write_text(json.dumps(items, ensure_ascii=False), "utf-8")
    out = subprocess.run(
        [str(ANCO), "evaluate", str(src), "--config_n_best", "10", "--stable"],
        check=True,
        capture_output=True,
        text=True,
        timeout=120,
    )
    result: dict[str, Any] = json.loads(out.stdout)
    return result


def test_user_dictionary_changes_the_top_candidate(tmp_path: Path) -> None:
    # 標準辞書に無い造語。辞書なしでは出ず、辞書ありで出ることだけを確かめる (配線確認)。
    case = ConversionCase(
        id="w1",
        category="term",
        project="p",
        split="test",
        input="こともすこーぷ",
        left_context=None,
        expected=("KotoScope",),
    )
    dicts = {"p": [UserDictItem("KotoScope", "コトモスコープ")]}
    runs = {}
    for cond in ("baseline", "kotoscope"):
        built = build_evaluate_input([case], cond, dicts)
        raw = _evaluate(built.items, tmp_path, cond)
        runs[cond] = normalize_results(raw, built.manifest, commit=COMMIT, condition=cond)
    assert "KotoScope" not in runs["baseline"]["results"][0]["candidates"]
    assert runs["kotoscope"]["results"][0]["candidates"][0] == "KotoScope"


def test_dictionary_does_not_leak_to_the_next_item(tmp_path: Path) -> None:
    # 項目ごとに importDynamicUserDictionary で置き換わるので、次の項目に辞書が残らない。
    with_dict = {
        "query": "こともすこーぷ",
        "answer": ["KotoScope"],
        "tag": ["a"],
        "user_dictionary": [{"word": "KotoScope", "reading": "コトモスコープ"}],
    }
    without = {"query": "こともすこーぷ", "answer": ["KotoScope"], "tag": ["b"]}
    raw = _evaluate([with_dict, without], tmp_path, "leak")
    assert raw["items"][0]["max_rank"] == 0
    assert raw["items"][1]["max_rank"] == -1


def test_output_is_deterministic(tmp_path: Path) -> None:
    items = [{"query": "くばねてぃすのくらすた", "answer": ["Kubernetesのクラスタ"], "tag": []}]
    first = _evaluate(items, tmp_path, "d1")
    second = _evaluate(items, tmp_path, "d2")
    assert first == second
