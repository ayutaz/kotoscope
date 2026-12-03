"""Quality checks run against the released data files (not against fixtures)."""

import hashlib
import json
import re
from pathlib import Path
from typing import Any

import pytest

from kotoscope_tools.bench_data.checks import (
    check_dataset,
    check_expected_in_sources,
    validate_case,
    validate_term,
)
from kotoscope_tools.bench_data.fetch import read_lock

ROOT = Path(__file__).resolve().parents[3]
V0 = ROOT / "datasets" / "kotoscope-bench" / "v0"
EXT = ROOT / "datasets" / "external" / "ajimee-bench"
CACHE = ROOT / "datasets" / "cache"

pytestmark = pytest.mark.skipif(not (V0 / "manifest.json").exists(), reason="bench data not built")


def _rows(path: Path) -> list[dict[str, Any]]:
    return [json.loads(x) for x in path.read_text(encoding="utf-8").splitlines() if x]


def test_terms_rows_are_valid() -> None:
    errs = [e for r in _rows(V0 / "terms.jsonl") for e in validate_term(r)]
    assert errs == []


def test_conversion_rows_are_valid() -> None:
    errs = [e for r in _rows(V0 / "conversion.jsonl") for e in validate_case(r)]
    assert errs == []


def test_external_rows_are_valid_and_separate() -> None:
    rows = _rows(EXT / "conversion.jsonl")
    assert [e for r in rows for e in validate_case(r, external=True)] == []
    v0_sources = {r["source"].split("@")[0] for r in _rows(V0 / "conversion.jsonl")}
    assert "azooKey/AJIMEE-Bench" not in v0_sources  # CC BY-SA kept out of v0


def test_no_duplicates_no_leaks_and_project_level_split() -> None:
    assert check_dataset(_rows(V0 / "terms.jsonl"), _rows(V0 / "conversion.jsonl")) == []


def test_manifest_counts_and_hashes_match() -> None:
    m = json.loads((V0 / "manifest.json").read_text(encoding="utf-8"))
    assert m["name"] == "kotoscope-bench" and m["version"] == "0.1.0"
    for name, meta in m["files"].items():
        data = (V0 / name).read_bytes()
        assert meta["count"] == len([x for x in data.splitlines() if x])
        assert m["sha256"][name] == hashlib.sha256(data).hexdigest()
    for s in m["sources"]:
        assert set(s) == {"project", "repo_url", "commit", "license", "split"}
        assert re.fullmatch(r"[0-9a-f]{40}", s["commit"])
        assert s["split"] in ("dev", "test")
    projects = [s["project"] for s in m["sources"]]
    assert len(projects) == len(set(projects))


def test_project_splits_match_manifest() -> None:
    m = json.loads((V0 / "manifest.json").read_text(encoding="utf-8"))
    split_of = {s["project"]: s["split"] for s in m["sources"]}
    for r in _rows(V0 / "terms.jsonl") + _rows(V0 / "conversion.jsonl"):
        if r["project"] and r["annotation"] != "synthetic-template":
            assert split_of[r["project"]] == r["split"], r["id"]


def test_term_kinds_use_core_vocabulary() -> None:
    vocab = {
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
    assert {r["kind"] for r in _rows(V0 / "terms.jsonl")} <= vocab | {None}


def test_category_sizes_are_within_plan() -> None:
    rows = _rows(V0 / "conversion.jsonl")
    for cat in (
        "general",
        "engineer",
        "code_mixed",
        "marketing",
        "bizdev",
        "project_terms",
        "ja_en_mixed",
    ):
        n = sum(r["category"] == cat for r in rows)
        assert 100 <= n <= 1000, (cat, n)


def test_release_size_is_small() -> None:
    total = sum(f.stat().st_size for f in V0.rglob("*") if f.is_file())
    total += sum(f.stat().st_size for f in EXT.rglob("*") if f.is_file())
    assert total < 10 * 1024 * 1024


@pytest.mark.skipif(not CACHE.exists(), reason="datasets/cache not fetched")
def test_expected_text_exists_in_pinned_sources() -> None:
    lock = read_lock(V0 / "sources.lock.json")
    if not all((CACHE / n).exists() for n, e in lock.items() if e["role"] == "docs"):
        pytest.skip("docs repositories not in cache")
    assert check_expected_in_sources(_rows(V0 / "conversion.jsonl"), lock, CACHE) == []


@pytest.mark.skipif(not CACHE.exists(), reason="datasets/cache not fetched")
def test_mozc_cases_match_source_lines() -> None:
    for r in _rows(V0 / "conversion.jsonl"):
        if not r["source"].startswith("google/mozc@"):
            continue
        path, line = r["source"].split(":", 1)[1].split("#L")
        f = CACHE / "mozc-quality-regression" / path
        if not f.exists():
            pytest.skip("mozc not in cache")
        cols = f.read_text(encoding="utf-8").split("\n")[int(line) - 1].split("\t")
        assert cols[1] == r["input"] and cols[2] == r["expected"][0]
