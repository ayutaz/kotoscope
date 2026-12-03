"""Tests for kotoscope_tools.bench_compare."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from kotoscope_tools import bench_compare
from kotoscope_tools.bench_compare import (
    collect_estimates,
    compare,
    format_duration,
    main,
)


def _write_estimate(root: Path, bench_id: str, mean_ns: float) -> Path:
    path = root / bench_id / "new" / "estimates.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    data = {
        "mean": {
            "confidence_interval": {
                "confidence_level": 0.95,
                "lower_bound": mean_ns * 0.9,
                "upper_bound": mean_ns * 1.1,
            },
            "point_estimate": mean_ns,
            "standard_error": 1.0,
        },
        "median": {"point_estimate": mean_ns},
    }
    path.write_text(json.dumps(data), encoding="utf-8")
    return path


@pytest.fixture(autouse=True)
def _no_gha(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)


# --- collect_estimates -------------------------------------------------------


def test_collect_estimates_uses_relative_ids(tmp_path: Path) -> None:
    _write_estimate(tmp_path, "lookup/exact", 100.0)
    _write_estimate(tmp_path, "lookup/prefix/1000", 250.5)
    # criterion also writes base/ and change/ directories; they must be ignored.
    base = tmp_path / "lookup" / "exact" / "base" / "estimates.json"
    base.parent.mkdir(parents=True)
    base.write_text(json.dumps({"mean": {"point_estimate": 1.0}}), encoding="utf-8")

    result = collect_estimates(tmp_path)

    assert result == {"lookup/exact": 100.0, "lookup/prefix/1000": 250.5}


def test_collect_estimates_missing_dir_returns_empty(tmp_path: Path) -> None:
    assert collect_estimates(tmp_path / "nope") == {}


def test_collect_estimates_skips_broken_json(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    _write_estimate(tmp_path, "ok", 10.0)
    broken = tmp_path / "broken" / "new" / "estimates.json"
    broken.parent.mkdir(parents=True)
    broken.write_text("{not json", encoding="utf-8")
    missing_key = tmp_path / "nokey" / "new" / "estimates.json"
    missing_key.parent.mkdir(parents=True)
    missing_key.write_text(json.dumps({"median": {"point_estimate": 1}}), encoding="utf-8")

    result = collect_estimates(tmp_path)

    assert result == {"ok": 10.0}
    err = capsys.readouterr().err
    assert "broken/new/estimates.json" in err
    assert "nokey/new/estimates.json" in err


# --- compare -----------------------------------------------------------------


def test_compare_only_reports_large_regressions() -> None:
    baseline = {"a": 100.0, "b": 100.0, "c": 100.0, "d": 100.0, "only_base": 1.0}
    current = {"a": 131.0, "b": 129.0, "c": 50.0, "d": 300.0, "only_cur": 1.0}

    result = compare(baseline, current, threshold_pct=30.0)

    assert result.compared == 4
    assert [r.bench_id for r in result.regressions] == ["d", "a"]  # worst first
    assert result.regressions[0].change_pct == pytest.approx(200.0)
    assert result.regressions[1].change_pct == pytest.approx(31.0)
    assert result.only_baseline == ["only_base"]
    assert result.only_current == ["only_cur"]


def test_compare_exact_threshold_is_not_regression() -> None:
    result = compare({"a": 100.0}, {"a": 130.0}, threshold_pct=30.0)
    assert result.regressions == []


def test_compare_ignores_non_positive_baseline() -> None:
    result = compare({"a": 0.0}, {"a": 100.0}, threshold_pct=30.0)
    assert result.regressions == []


# --- format_duration ---------------------------------------------------------


@pytest.mark.parametrize(
    ("ns", "expected"),
    [
        (12.345, "12.35 ns"),
        (1_500.0, "1.50 µs"),
        (2_500_000.0, "2.50 ms"),
        (3_000_000_000.0, "3.00 s"),
    ],
)
def test_format_duration(ns: float, expected: str) -> None:
    assert format_duration(ns) == expected


# --- main --------------------------------------------------------------------


def _setup(tmp_path: Path, base: dict[str, float], cur: dict[str, float]) -> tuple[Path, Path]:
    bdir = tmp_path / "baseline"
    cdir = tmp_path / "current"
    for k, v in base.items():
        _write_estimate(bdir, k, v)
    for k, v in cur.items():
        _write_estimate(cdir, k, v)
    return bdir, cdir


def test_main_no_regression(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    bdir, cdir = _setup(tmp_path, {"x/y": 100.0}, {"x/y": 110.0})

    rc = main(["--baseline", str(bdir), "--current", str(cdir)])

    assert rc == 0
    out = capsys.readouterr().out
    assert "No significant regressions" in out
    assert "1 benchmark" in out


def test_main_regression_warns_but_returns_zero(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    bdir, cdir = _setup(
        tmp_path,
        {"lookup/exact": 100.0, "ok": 100.0},
        {
            "lookup/exact": 200.0,
            "ok": 90.0,
        },
    )

    rc = main(["--baseline", str(bdir), "--current", str(cdir)])

    assert rc == 0
    captured = capsys.readouterr()
    assert "| Benchmark | Baseline | Current | Change |" in captured.out
    assert "| `lookup/exact` | 100.00 ns | 200.00 ns | +100.0% |" in captured.out
    assert "`ok`" not in captured.out
    assert "::warning" in captured.err
    assert "lookup/exact" in captured.err


def test_main_fail_flag_returns_one(tmp_path: Path) -> None:
    bdir, cdir = _setup(tmp_path, {"a": 100.0}, {"a": 200.0})
    assert main(["--baseline", str(bdir), "--current", str(cdir), "--fail"]) == 1


def test_main_fail_flag_without_regression_returns_zero(tmp_path: Path) -> None:
    bdir, cdir = _setup(tmp_path, {"a": 100.0}, {"a": 100.0})
    assert main(["--baseline", str(bdir), "--current", str(cdir), "--fail"]) == 0


def test_main_custom_threshold(tmp_path: Path) -> None:
    bdir, cdir = _setup(tmp_path, {"a": 100.0}, {"a": 115.0})
    args = ["--baseline", str(bdir), "--current", str(cdir), "--fail"]
    assert main(args) == 0
    assert main([*args, "--threshold-pct", "10"]) == 1


def test_main_writes_summary(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    bdir, cdir = _setup(tmp_path, {"a": 100.0}, {"a": 200.0})
    summary = tmp_path / "summary.md"
    summary.write_text("existing\n", encoding="utf-8")

    main(["--baseline", str(bdir), "--current", str(cdir), "--summary", str(summary)])

    text = summary.read_text(encoding="utf-8")
    assert text.startswith("existing\n")
    assert "| `a` |" in text
    assert text.count("Benchmark comparison") == 1
    assert capsys.readouterr().out.strip() in text


@pytest.mark.parametrize("make_dir", [False, True])
def test_main_missing_or_empty_baseline(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], make_dir: bool
) -> None:
    _, cdir = _setup(tmp_path, {}, {"a": 200.0})
    bdir = tmp_path / "baseline"
    if make_dir:
        bdir.mkdir()
    summary = tmp_path / "s.md"

    rc = main(
        ["--baseline", str(bdir), "--current", str(cdir), "--fail", "--summary", str(summary)]
    )

    assert rc == 0
    out = capsys.readouterr().out
    assert "nothing to compare" in out
    assert "nothing to compare" in summary.read_text(encoding="utf-8")


def test_main_missing_current_is_warning_only(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    bdir, _ = _setup(tmp_path, {"a": 100.0}, {})

    rc = main(["--baseline", str(bdir), "--current", str(tmp_path / "cur"), "--fail"])

    assert rc == 0
    captured = capsys.readouterr()
    assert "nothing to compare" in captured.out
    assert "warning" in captured.err


def test_main_no_common_benchmarks(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    bdir, cdir = _setup(tmp_path, {"a": 100.0}, {"b": 500.0})

    rc = main(["--baseline", str(bdir), "--current", str(cdir), "--fail"])

    assert rc == 0
    out = capsys.readouterr().out
    assert "0 benchmarks" in out
    assert "only in current" in out.lower()


def test_main_rejects_negative_threshold(tmp_path: Path) -> None:
    with pytest.raises(SystemExit) as exc:
        main(["--baseline", str(tmp_path), "--current", str(tmp_path), "--threshold-pct", "-1"])
    assert exc.value.code == 2


def test_module_has_docstring() -> None:
    assert bench_compare.__doc__
