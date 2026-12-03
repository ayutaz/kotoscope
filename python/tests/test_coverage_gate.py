"""Tests for kotoscope_tools.coverage_gate."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

import pytest

from kotoscope_tools import coverage_gate
from kotoscope_tools.coverage_gate import (
    CoverageEntry,
    normalize_name,
    parse_lcov,
    parse_python_json,
)


@pytest.fixture(autouse=True)
def _clean_env(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("KOTOSCOPE_COVERAGE_MODE", raising=False)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)


def lcov_record(sf: str, lf: int | None = None, lh: int | None = None, da: str = "") -> str:
    lines = [f"SF:{sf}"]
    if da:
        lines.extend(f"DA:{item}" for item in da.split())
    if lf is not None:
        lines.append(f"LF:{lf}")
    if lh is not None:
        lines.append(f"LH:{lh}")
    lines.append("end_of_record")
    return "\n".join(lines) + "\n"


def write(path: Path, text: str) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


def make_lcov(root: Path, name: str, records: list[str]) -> Path:
    return write(root / name, "TN:\n" + "".join(records))


# --- parsing -----------------------------------------------------------------


def test_parse_lcov_aggregates_by_crate_with_lf_lh(tmp_path: Path) -> None:
    lcov = make_lcov(
        tmp_path,
        "lcov.info",
        [
            lcov_record(str(tmp_path / "crates/kotoscope-core/src/lib.rs"), 10, 9),
            lcov_record(str(tmp_path / "crates/kotoscope-core/src/norm.rs"), 10, 8),
            lcov_record("crates/kotoscope-security/src/lib.rs", 4, 4),
        ],
    )
    result = parse_lcov(lcov, tmp_path)
    assert result["kotoscope-core"] == CoverageEntry("kotoscope-core", 17, 20)
    assert result["kotoscope-security"] == CoverageEntry("kotoscope-security", 4, 4)


def test_parse_lcov_counts_da_lines_when_no_lf_lh(tmp_path: Path) -> None:
    lcov = make_lcov(
        tmp_path,
        "lcov.info",
        [lcov_record("crates/kotoscope-reading/src/lib.rs", da="1,1 2,0 3,5,abc 3,0 4,0")],
    )
    result = parse_lcov(lcov, tmp_path)
    # line 3 is listed twice; it counts once and is covered.
    assert result["kotoscope-reading"] == CoverageEntry("kotoscope-reading", 2, 4)


def test_parse_lcov_ignores_files_outside_crates(tmp_path: Path) -> None:
    lcov = make_lcov(
        tmp_path,
        "lcov.info",
        [
            lcov_record(str(tmp_path / "build.rs"), 5, 0),
            lcov_record("/elsewhere/crates/foo/src/lib.rs", 5, 0),
            lcov_record("crates/kotoscope-core/src/lib.rs", 2, 1),
            lcov_record("crates/lonely.rs", 3, 0),
        ],
    )
    result = parse_lcov(lcov, tmp_path)
    assert set(result) == {"kotoscope-core"}


def test_parse_lcov_zero_lines_is_na(tmp_path: Path) -> None:
    lcov = make_lcov(tmp_path, "lcov.info", [lcov_record("crates/kotoscope-cli/src/main.rs", 0, 0)])
    entry = parse_lcov(lcov, tmp_path)["kotoscope-cli"]
    assert entry.percent is None


def test_parse_lcov_malformed_number_raises(tmp_path: Path) -> None:
    lcov = write(tmp_path / "lcov.info", "SF:crates/a/src/lib.rs\nLF:abc\nend_of_record\n")
    with pytest.raises(coverage_gate.InputError) as exc:
        parse_lcov(lcov, tmp_path)
    assert exc.value.line == 2


def test_parse_python_json_percent_covered(tmp_path: Path) -> None:
    path = write(
        tmp_path / "cov.json",
        json.dumps(
            {"totals": {"percent_covered": 83.5, "covered_lines": 167, "num_statements": 200}}
        ),
    )
    entry = parse_python_json(path)
    assert entry.name == "python"
    assert entry.percent == pytest.approx(83.5)
    assert (entry.covered, entry.total) == (167, 200)


def test_parse_python_json_falls_back_to_counts(tmp_path: Path) -> None:
    path = write(
        tmp_path / "cov.json",
        json.dumps({"totals": {"covered_lines": 3, "num_statements": 4}}),
    )
    assert parse_python_json(path).percent == pytest.approx(75.0)


@pytest.mark.parametrize("payload", ["{not json", json.dumps({"totals": {}}), json.dumps([1])])
def test_parse_python_json_invalid(tmp_path: Path, payload: str) -> None:
    path = write(tmp_path / "cov.json", payload)
    with pytest.raises(coverage_gate.InputError):
        parse_python_json(path)


@pytest.mark.parametrize(
    ("given", "expected"),
    [
        ("core", "kotoscope-core"),
        ("kotoscope-core", "kotoscope-core"),
        ("python", "python"),
        ("dictionary", "kotoscope-dictionary"),
    ],
)
def test_normalize_name(given: str, expected: str) -> None:
    assert normalize_name(given) == expected


# --- CLI ---------------------------------------------------------------------


def standard_lcov(root: Path, core_hit: int = 95, other_hit: int = 85) -> Path:
    return make_lcov(
        root,
        "lcov.info",
        [
            lcov_record("crates/kotoscope-core/src/lib.rs", 100, core_hit),
            lcov_record("crates/kotoscope-ranking/src/lib.rs", 100, other_hit),
        ],
    )


def run(root: Path, *args: str) -> int:
    return coverage_gate.main(["--root", str(root), *args])


def test_all_targets_met_returns_zero(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    lcov = standard_lcov(tmp_path)
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "fail") == 0
    out = capsys.readouterr().out
    assert "| Crate | Lines | Coverage | Target | Status | Δ vs base |" in out
    assert "| kotoscope-core | 95/100 | 95.00% | 90% |" in out
    assert "| kotoscope-ranking | 85/100 | 85.00% | 80% |" in out


def test_warn_mode_below_target_returns_zero(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lcov = standard_lcov(tmp_path, core_hit=50)
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "warn") == 0
    captured = capsys.readouterr()
    assert "Below target" in captured.out
    assert "kotoscope-core" in captured.err
    assert "warning" in captured.err


def test_fail_mode_below_target_returns_one(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lcov = standard_lcov(tmp_path, core_hit=50)
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "fail") == 1
    assert "kotoscope-core" in capsys.readouterr().err


def test_mode_defaults_to_warn(tmp_path: Path) -> None:
    lcov = standard_lcov(tmp_path, core_hit=50)
    assert run(tmp_path, "--lcov", str(lcov)) == 0


def test_mode_from_environment(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    lcov = standard_lcov(tmp_path, core_hit=50)
    monkeypatch.setenv("KOTOSCOPE_COVERAGE_MODE", "fail")
    assert run(tmp_path, "--lcov", str(lcov)) == 1
    # The flag wins over the environment.
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "warn") == 0


def test_invalid_mode_in_environment_is_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    lcov = standard_lcov(tmp_path)
    monkeypatch.setenv("KOTOSCOPE_COVERAGE_MODE", "strict")
    assert run(tmp_path, "--lcov", str(lcov)) == 2
    assert "KOTOSCOPE_COVERAGE_MODE" in capsys.readouterr().err


def test_threshold_override_with_short_name(tmp_path: Path) -> None:
    lcov = standard_lcov(tmp_path, core_hit=85)
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "fail") == 1
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "fail", "--threshold", "core=85") == 0
    assert (
        run(
            tmp_path,
            "--lcov",
            str(lcov),
            "--mode",
            "fail",
            "--threshold",
            "kotoscope-core=84.5",
        )
        == 0
    )


def test_default_threshold_applies_to_unknown_crates(tmp_path: Path) -> None:
    lcov = standard_lcov(tmp_path, other_hit=85)
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "fail", "--default-threshold", "90") == 1
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "fail", "--default-threshold", "85") == 0


@pytest.mark.parametrize(
    "args",
    [
        ["--threshold", "core"],
        ["--threshold", "core=abc"],
        ["--threshold", "core=101"],
        ["--threshold", "=50"],
        ["--default-threshold", "-1"],
    ],
)
def test_invalid_thresholds_are_errors(tmp_path: Path, args: list[str]) -> None:
    lcov = standard_lcov(tmp_path)
    assert run(tmp_path, "--lcov", str(lcov), *args) == 2


def test_missing_lcov_is_error(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert run(tmp_path, "--lcov", str(tmp_path / "nope.info")) == 2
    assert "nope.info" in capsys.readouterr().err


def test_malformed_lcov_reports_path_and_line(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lcov = write(tmp_path / "lcov.info", "SF:crates/a/src/lib.rs\nLH:x\nend_of_record\n")
    assert run(tmp_path, "--lcov", str(lcov)) == 2
    assert "lcov.info:2:" in capsys.readouterr().err


def test_na_crate_does_not_fail(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    lcov = make_lcov(tmp_path, "lcov.info", [lcov_record("crates/kotoscope-cli/src/main.rs", 0, 0)])
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "fail") == 0
    assert "| kotoscope-cli | 0/0 | N/A | 80% | N/A |" in capsys.readouterr().out


def test_python_json_is_included(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    lcov = standard_lcov(tmp_path)
    py = write(
        tmp_path / "cov.json",
        json.dumps({"totals": {"percent_covered": 70.0, "covered_lines": 7, "num_statements": 10}}),
    )
    assert run(tmp_path, "--lcov", str(lcov), "--python-json", str(py), "--mode", "fail") == 1
    out = capsys.readouterr().out
    assert "| python | 7/10 | 70.00% | 80% |" in out
    assert run(tmp_path, "--lcov", str(lcov), "--python-json", str(py), "--mode", "fail",
               "--threshold", "python=70") == 0  # fmt: skip


def test_baseline_delta_and_drop_is_warning_only(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    current = standard_lcov(tmp_path, core_hit=94, other_hit=85)
    base = make_lcov(
        tmp_path,
        "base.info",
        [
            lcov_record("crates/kotoscope-core/src/lib.rs", 100, 96),
            lcov_record("crates/kotoscope-ranking/src/lib.rs", 100, 84),
        ],
    )
    code = run(tmp_path, "--lcov", str(current), "--baseline-lcov", str(base), "--mode", "fail")
    assert code == 0
    captured = capsys.readouterr()
    assert "| kotoscope-core | 94/100 | 94.00% | 90% | OK | -2.00pt |" in captured.out
    assert "| kotoscope-ranking | 85/100 | 85.00% | 80% | OK | +1.00pt |" in captured.out
    assert "Coverage drops vs base" in captured.out
    drops_section = captured.out.split("Coverage drops vs base", 1)[1]
    assert "kotoscope-core" in drops_section
    assert "kotoscope-ranking" not in drops_section
    assert "warning" in captured.err


def test_fail_on_drop(tmp_path: Path) -> None:
    current = standard_lcov(tmp_path, core_hit=94)
    base = make_lcov(
        tmp_path, "base.info", [lcov_record("crates/kotoscope-core/src/lib.rs", 100, 96)]
    )
    args = ["--lcov", str(current), "--baseline-lcov", str(base)]
    assert run(tmp_path, *args) == 0
    assert run(tmp_path, *args, "--fail-on-drop") == 1


def test_small_drop_within_max_drop_is_ignored(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    current = make_lcov(
        tmp_path, "lcov.info", [lcov_record("crates/kotoscope-core/src/lib.rs", 1000, 950)]
    )
    base = make_lcov(
        tmp_path, "base.info", [lcov_record("crates/kotoscope-core/src/lib.rs", 1000, 951)]
    )
    args = ["--lcov", str(current), "--baseline-lcov", str(base), "--fail-on-drop"]
    assert run(tmp_path, *args) == 0  # -0.1pt exactly is not a drop
    out = capsys.readouterr().out
    assert "-0.10pt" in out
    assert run(tmp_path, *args, "--max-drop", "0.05") == 1


def test_baseline_python_json_delta(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    lcov = standard_lcov(tmp_path)
    py = write(tmp_path / "cov.json", json.dumps({"totals": {"percent_covered": 81.0}}))
    base_py = write(tmp_path / "base.json", json.dumps({"totals": {"percent_covered": 85.0}}))
    code = run(
        tmp_path,
        "--lcov",
        str(lcov),
        "--python-json",
        str(py),
        "--baseline-python-json",
        str(base_py),
        "--fail-on-drop",
    )
    assert code == 1
    assert "| python | - | 81.00% | 80% | OK | -4.00pt |" in capsys.readouterr().out


def test_new_crate_without_baseline_has_no_delta(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    current = standard_lcov(tmp_path)
    base = make_lcov(
        tmp_path, "base.info", [lcov_record("crates/kotoscope-core/src/lib.rs", 100, 95)]
    )
    assert run(tmp_path, "--lcov", str(current), "--baseline-lcov", str(base)) == 0
    out = capsys.readouterr().out
    assert "| kotoscope-ranking | 85/100 | 85.00% | 80% | OK | - |" in out
    assert "| kotoscope-core | 95/100 | 95.00% | 90% | OK | +0.00pt |" in out


def test_missing_baseline_file_is_warning(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lcov = standard_lcov(tmp_path)
    assert run(tmp_path, "--lcov", str(lcov), "--baseline-lcov", str(tmp_path / "x.info")) == 0
    assert "x.info" in capsys.readouterr().err


def test_summary_is_appended(tmp_path: Path) -> None:
    lcov = standard_lcov(tmp_path)
    summary = write(tmp_path / "summary.md", "existing\n")
    assert run(tmp_path, "--lcov", str(lcov), "--summary", str(summary)) == 0
    text = summary.read_text(encoding="utf-8")
    assert text.startswith("existing\n")
    assert "| kotoscope-core | 95/100 | 95.00% | 90% | OK | - |" in text


def test_github_annotations(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    lcov = standard_lcov(tmp_path, core_hit=50)
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "fail") == 1
    assert "::error" in capsys.readouterr().err
    assert run(tmp_path, "--lcov", str(lcov), "--mode", "warn") == 0
    assert "::warning" in capsys.readouterr().err


def test_relative_lcov_paths_resolve_against_root(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    standard_lcov(tmp_path)
    monkeypatch.chdir(tmp_path)
    assert coverage_gate.main(["--lcov", "lcov.info"]) == 0
    assert "kotoscope-core" in capsys.readouterr().out


def test_runs_as_module(tmp_path: Path) -> None:
    lcov = standard_lcov(tmp_path)
    proc = subprocess.run(
        [sys.executable, "-m", "kotoscope_tools.coverage_gate", "--lcov", str(lcov)],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0, proc.stderr
    assert "kotoscope-core" in proc.stdout
