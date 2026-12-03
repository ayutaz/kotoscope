import json
from pathlib import Path
from typing import Any

from kotoscope_tools.bench_data.build import cap_cases, category_for, make_manifest, sha256_file


def test_category_for() -> None:
    assert category_for("code", spread=1) == "code_mixed"
    assert category_for("latin", spread=2) == "project_terms"
    assert category_for("katakana", spread=1) == "project_terms"
    assert category_for("katakana", spread=4) == "engineer"
    assert category_for("acronym", spread=5) == "ja_en_mixed"


def _c(i: int, project: str, cat: str = "engineer") -> dict[str, Any]:
    return {"id": f"id{i}", "project": project, "category": cat}


def test_cap_cases_per_project_and_total_is_deterministic() -> None:
    cases = [_c(i, "a") for i in range(10)] + [_c(i + 100, "b") for i in range(3)]
    out = cap_cases(cases, per_project=4, total=6)
    assert len(out) == 6
    assert sum(c["project"] == "a" for c in out) <= 4
    assert cap_cases(list(reversed(cases)), per_project=4, total=6) == out


def test_make_manifest(tmp_path: Path) -> None:
    (tmp_path / "terms.jsonl").write_text('{"a":1}\n{"a":2}\n', encoding="utf-8")
    m = make_manifest(tmp_path, ["terms.jsonl"], [{"project": "k"}], "2026-12-03")
    assert m["name"] == "kotoscope-bench" and m["version"] == "0.1.0"
    assert m["files"] == {"terms.jsonl": {"count": 2}}
    assert m["sha256"]["terms.jsonl"] == sha256_file(tmp_path / "terms.jsonl")
    json.dumps(m)


def test_term_kind_maps_to_core_vocabulary() -> None:
    from kotoscope_tools.bench_data.build import term_kind

    assert term_kind("katakana", "コンテナ") == "tech_term"
    assert term_kind("acronym", "API") == "abbreviation"
    assert term_kind("latin", "Kubernetes") is None
    assert term_kind("code", "kubectl apply") == "command"
    assert term_kind("code", "package.json") == "file_path"
    assert term_kind("code", "useState") == "identifier"
    assert term_kind("code", "import.meta.glob()") == "identifier"


def test_manifest_sources_unique_projects_and_dev_test_only() -> None:
    from kotoscope_tools.bench_data.build import manifest_sources

    def e(name: str, project: str | None, role: str) -> dict[str, Any]:
        return {
            "name": name,
            "project": project,
            "role": role,
            "repo_url": "u",
            "commit": "c" * 40,
            "license": "MIT",
        }

    lock = {
        "k-docs": e("k-docs", "k", "docs"),
        "k-code": e("k-code", "k", "code"),
        "mozc-quality-regression": e("mozc-quality-regression", None, "external"),
        "ajimee-bench": e("ajimee-bench", None, "external"),
    }
    src = manifest_sources(lock, {"k": "test"})
    assert [(s["project"], s["split"]) for s in src] == [
        ("k", "test"),
        ("mozc-quality-regression-dev", "dev"),
        ("mozc-quality-regression-test", "test"),
    ]
