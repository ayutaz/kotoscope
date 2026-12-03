"""``python -m kotoscope_tools.anco`` のサブコマンドのテスト (anco 本体は使わない)。"""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from kotoscope_tools.anco.cli import main

COMMIT = "6da817432df43103904332a237a424a1ff015d14"
HEADER = json.dumps({"format": "kotoscope-dictionary", "version": 1})


def _write_dict(path: Path, *entries: tuple[str, str]) -> Path:
    lines = [HEADER] + [
        json.dumps({"surface": s, "readings": [{"kana": k}]}, ensure_ascii=False)
        for s, k in entries
    ]
    path.write_text("\n".join(lines) + "\n", "utf-8")
    return path


def _write_cases(path: Path) -> Path:
    rows = [
        {
            "id": "a1",
            "category": "term",
            "project": "alpha",
            "split": "test",
            "input": "あるふぁご",
            "left_context": None,
            "expected": ["Alpha語"],
            "annotation": "",
            "source": "t",
        },
        {
            "id": "b1",
            "category": "term",
            "project": "beta",
            "split": "test",
            "input": "べーたご",
            "left_context": "前文",
            "expected": ["Beta語"],
            "annotation": "",
            "source": "t",
        },
        {
            "id": "b2",
            "category": "term",
            "project": "beta",
            "split": "train",
            "input": "べーた",
            "left_context": None,
            "expected": ["Beta"],
            "annotation": "",
            "source": "t",
        },
    ]
    path.write_text("\n".join(json.dumps(r, ensure_ascii=False) for r in rows) + "\n", "utf-8")
    return path


def test_convert_dict(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    src = _write_dict(tmp_path / "d.jsonl", ("Alpha語", "あるふぁご"), ("GitHub", "github"))
    out = tmp_path / "d.json"
    assert main(["convert-dict", str(src), "--out", str(out)]) == 0
    assert json.loads(out.read_text("utf-8")) == [{"word": "Alpha語", "reading": "アルファゴ"}]
    assert "skipped" in capsys.readouterr().err


def test_make_inputs_writes_one_file_per_condition(tmp_path: Path) -> None:
    cases = _write_cases(tmp_path / "conversion.jsonl")
    da = _write_dict(tmp_path / "alpha.jsonl", ("Alpha語", "あるふぁご"))
    db = _write_dict(tmp_path / "beta.jsonl", ("Beta語", "べーたご"))
    out_dir = tmp_path / "inputs"
    rc = main(
        [
            "make-inputs",
            "--cases",
            str(cases),
            "--split",
            "test",
            "--dict",
            f"alpha={da}",
            "--dict",
            f"beta={db}",
            "--condition",
            "baseline",
            "--condition",
            "kotoscope",
            "--condition",
            "oracle",
            "--condition",
            "cross-project",
            "--cross-project",
            "alpha=beta",
            "--cross-project",
            "beta=alpha",
            "--out-dir",
            str(out_dir),
        ]
    )
    assert rc == 0
    for cond in ("baseline", "kotoscope", "oracle", "cross-project"):
        items = json.loads((out_dir / f"{cond}.anco-input.json").read_text("utf-8"))
        manifest = json.loads((out_dir / f"{cond}.manifest.json").read_text("utf-8"))
        assert [i["query"] for i in items] == ["あるふぁご", "べーたご"]
        assert manifest["condition"] == cond
        assert [m["id"] for m in manifest["entries"]] == ["a1", "b1"]
    ks = json.loads((out_dir / "kotoscope.anco-input.json").read_text("utf-8"))
    assert ks[0]["user_dictionary"] == [{"word": "Alpha語", "reading": "アルファゴ"}]
    cp = json.loads((out_dir / "cross-project.anco-input.json").read_text("utf-8"))
    assert cp[0]["user_dictionary"] == [{"word": "Beta語", "reading": "ベータゴ"}]


def test_make_inputs_rejects_bad_dict_spec(tmp_path: Path) -> None:
    cases = _write_cases(tmp_path / "conversion.jsonl")
    with pytest.raises(SystemExit):
        main(
            [
                "make-inputs",
                "--cases",
                str(cases),
                "--dict",
                "nopath",
                "--condition",
                "kotoscope",
                "--out-dir",
                str(tmp_path),
            ]
        )


def test_make_inputs_reports_missing_project_dictionary(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    cases = _write_cases(tmp_path / "conversion.jsonl")
    da = _write_dict(tmp_path / "alpha.jsonl", ("Alpha語", "あるふぁご"))
    rc = main(
        [
            "make-inputs",
            "--cases",
            str(cases),
            "--dict",
            f"alpha={da}",
            "--condition",
            "kotoscope",
            "--out-dir",
            str(tmp_path / "o"),
        ]
    )
    assert rc == 2
    assert "beta" in capsys.readouterr().err


def test_normalize_and_summary(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    cases = _write_cases(tmp_path / "conversion.jsonl")
    out_dir = tmp_path / "inputs"
    assert (
        main(
            [
                "make-inputs",
                "--cases",
                str(cases),
                "--split",
                "test",
                "--condition",
                "baseline",
                "--out-dir",
                str(out_dir),
            ]
        )
        == 0
    )
    anco_out = tmp_path / "anco.json"
    anco_out.write_text(
        json.dumps(
            {
                "items": [
                    {"query": "あるふぁご", "outputs": [{"text": "Alpha語", "score": -1}]},
                    {
                        "query": "べーたご",
                        "outputs": [
                            {"text": "ベータ語", "score": -1},
                            {"text": "Beta語", "score": -2},
                        ],
                    },
                ]
            },
            ensure_ascii=False,
        ),
        "utf-8",
    )
    result = tmp_path / "baseline.json"
    assert (
        main(
            [
                "normalize",
                "--anco-output",
                str(anco_out),
                "--manifest",
                str(out_dir / "baseline.manifest.json"),
                "--commit",
                COMMIT,
                "--out",
                str(result),
            ]
        )
        == 0
    )
    normalized = json.loads(result.read_text("utf-8"))
    assert normalized["engine"] == f"anco@{COMMIT}"
    assert normalized["condition"] == "baseline"
    assert normalized["results"][1] == {"id": "b1", "candidates": ["ベータ語", "Beta語"]}
    capsys.readouterr()
    assert main(["summary", "--cases", str(cases), "--k", "1", "--k", "2", str(result)]) == 0
    out = capsys.readouterr().out
    assert "baseline" in out
    assert "top1=1/2" in out
    assert "top2=2/2" in out
