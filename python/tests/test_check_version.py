"""Tests for kotoscope_tools.check_version."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import pytest

from kotoscope_tools import check_version
from kotoscope_tools.check_version import is_semver, main

ROOT_TOML = """\
[workspace]
resolver = "2"
members = ["crates/*"]

[workspace.package]
version = "{version}"
edition = "2021"

[workspace.dependencies]
kotoscope-core = {{ path = "crates/kotoscope-core", version = "{dep_version}" }}
serde = {{ version = "1", features = ["derive"] }}
anyhow = "1"
"""

CRATE_WS = """\
[package]
name = "{name}"
version.workspace = true
edition.workspace = true

[dependencies]
serde.workspace = true
"""

CRATE_LITERAL = """\
[package]
name = "{name}"
edition = "2021"
version = "{version}"
"""


def make_repo(
    root: Path,
    *,
    version: str = "0.1.0",
    dep_version: str | None = None,
    crates: dict[str, str] | None = None,
    changelog: str | None = None,
) -> Path:
    root.mkdir(parents=True, exist_ok=True)
    (root / "Cargo.toml").write_text(
        ROOT_TOML.format(version=version, dep_version=dep_version or version),
        encoding="utf-8",
    )
    if crates is None:
        crates = {"kotoscope-core": CRATE_WS.format(name="kotoscope-core")}
    for name, text in crates.items():
        crate_dir = root / "crates" / name
        crate_dir.mkdir(parents=True, exist_ok=True)
        (crate_dir / "Cargo.toml").write_text(text, encoding="utf-8")
    if changelog is not None:
        (root / "CHANGELOG.md").write_text(changelog, encoding="utf-8")
    return root


@pytest.fixture(autouse=True)
def _no_gha(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)


# --- semver -------------------------------------------------------------------------


@pytest.mark.parametrize(
    "value",
    ["0.1.0", "1.2.3", "10.20.30", "1.0.0-rc.1", "1.0.0-alpha", "1.0.0-alpha.beta+build.5"],
)
def test_is_semver_accepts(value: str) -> None:
    assert is_semver(value)


@pytest.mark.parametrize("value", ["1.0", "v1.0.0", "01.0.0", "1.0.0-", "1.0.0-01", "a.b.c", ""])
def test_is_semver_rejects(value: str) -> None:
    assert not is_semver(value)


# --- happy paths --------------------------------------------------------------------


def test_consistent_workspace_succeeds(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = make_repo(tmp_path / "repo")
    assert main(["--root", str(root)]) == 0
    captured = capsys.readouterr()
    assert captured.out.strip() == "0.1.0"
    # CHANGELOG missing without --tag / --require-changelog is only a warning.
    assert "CHANGELOG.md" in captured.err
    assert "warning" in captured.err


def test_literal_crate_version_matching_is_ok(tmp_path: Path) -> None:
    crates = {
        "kotoscope-core": CRATE_WS.format(name="kotoscope-core"),
        "kotoscope-cli": CRATE_LITERAL.format(name="kotoscope-cli", version="0.1.0"),
    }
    root = make_repo(tmp_path / "repo", crates=crates, changelog="## [0.1.0]\n")
    assert main(["--root", str(root)]) == 0


def test_inline_table_workspace_version_is_ok(tmp_path: Path) -> None:
    crate = '[package]\nname = "x"\nversion = { workspace = true }\n'
    root = make_repo(tmp_path / "repo", crates={"x": crate})
    assert main(["--root", str(root)]) == 0


def test_tag_and_changelog_success(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = make_repo(
        tmp_path / "repo",
        version="1.2.0-rc.1",
        changelog="# Changelog\n\n## [1.2.0-rc.1] - 2026-01-01\n\n- stuff\n",
    )
    assert main(["--root", str(root), "--tag", "refs/tags/v1.2.0-rc.1"]) == 0
    captured = capsys.readouterr()
    assert captured.out.strip() == "1.2.0-rc.1"
    assert captured.err == ""


@pytest.mark.parametrize(
    "heading",
    ["## [0.1.0]", "## 0.1.0", "## v0.1.0", "## [0.1.0] - 2026-01-01", "## v0.1.0 - 2026-01-01"],
)
def test_changelog_heading_variants(tmp_path: Path, heading: str) -> None:
    root = make_repo(tmp_path / "repo", changelog=f"# Changelog\n\n{heading}\n")
    assert main(["--root", str(root), "--tag", "v0.1.0"]) == 0


def test_github_output_is_appended(tmp_path: Path) -> None:
    root = make_repo(tmp_path / "repo", changelog="## 0.1.0\n")
    out = tmp_path / "gh_output"
    out.write_text("previous=1\n", encoding="utf-8")
    assert main(["--root", str(root), "--github-output", str(out)]) == 0
    assert out.read_text(encoding="utf-8") == "previous=1\nversion=0.1.0\n"


def test_github_output_not_written_on_failure(tmp_path: Path) -> None:
    root = make_repo(tmp_path / "repo", dep_version="0.0.9")
    out = tmp_path / "gh_output"
    assert main(["--root", str(root), "--github-output", str(out)]) == 1
    assert not out.exists()


def test_root_defaults_to_cwd(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path / "repo", changelog="## 0.1.0\n")
    monkeypatch.chdir(root)
    assert main([]) == 0
    assert capsys.readouterr().out.strip() == "0.1.0"


# --- failures -----------------------------------------------------------------------


def test_missing_root_cargo_toml(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert main(["--root", str(tmp_path)]) == 1
    assert "Cargo.toml" in capsys.readouterr().err


def test_invalid_toml_reports_line(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    (tmp_path / "Cargo.toml").write_text('[workspace]\nmembers = [\n"a"\nbroken =\n', "utf-8")
    assert main(["--root", str(tmp_path)]) == 1
    err = capsys.readouterr().err
    assert "Cargo.toml:" in err
    assert "invalid TOML" in err


def test_missing_workspace_version(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    (tmp_path / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/*"]\n', "utf-8")
    assert main(["--root", str(tmp_path)]) == 1
    assert "[workspace.package].version" in capsys.readouterr().err


def test_non_semver_workspace_version(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = make_repo(tmp_path / "repo", version="1.0")
    assert main(["--root", str(root)]) == 1
    err = capsys.readouterr().err
    assert "Cargo.toml:6: " in err
    assert "SemVer" in err


def test_crate_version_mismatch(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    crates = {"kotoscope-cli": CRATE_LITERAL.format(name="kotoscope-cli", version="0.2.0")}
    root = make_repo(tmp_path / "repo", crates=crates)
    assert main(["--root", str(root)]) == 1
    captured = capsys.readouterr()
    assert "crates/kotoscope-cli/Cargo.toml:4: " in captured.err
    assert "0.2.0" in captured.err
    assert captured.out == ""


def test_crate_without_version(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    crates = {"x": '[package]\nname = "x"\n'}
    root = make_repo(tmp_path / "repo", crates=crates)
    assert main(["--root", str(root)]) == 1
    assert "crates/x/Cargo.toml" in capsys.readouterr().err


def test_crate_workspace_false_is_error(tmp_path: Path) -> None:
    crates = {"x": '[package]\nname = "x"\nversion = { workspace = false }\n'}
    root = make_repo(tmp_path / "repo", crates=crates)
    assert main(["--root", str(root)]) == 1


def test_invalid_crate_toml(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = make_repo(tmp_path / "repo", crates={"x": "[package\n"})
    assert main(["--root", str(root)]) == 1
    assert "crates/x/Cargo.toml:1: " in capsys.readouterr().err


def test_internal_dependency_version_mismatch(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path / "repo", dep_version="0.0.9")
    assert main(["--root", str(root)]) == 1
    err = capsys.readouterr().err
    assert "Cargo.toml:10: " in err
    assert "kotoscope-core" in err
    # External deps (serde, anyhow) are not checked.
    assert "serde" not in err


def test_internal_dependency_without_version(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path / "repo")
    text = (root / "Cargo.toml").read_text(encoding="utf-8")
    text = text.replace(', version = "0.1.0" }', " }")
    (root / "Cargo.toml").write_text(text, encoding="utf-8")
    assert main(["--root", str(root)]) == 1
    assert "kotoscope-core" in capsys.readouterr().err


def test_internal_dependency_table_form(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = make_repo(tmp_path / "repo")
    text = (root / "Cargo.toml").read_text(encoding="utf-8")
    text += '\n[workspace.dependencies.kotoscope-extra]\npath = "crates/extra"\nversion = "9.9.9"\n'
    (root / "Cargo.toml").write_text(text, encoding="utf-8")
    assert main(["--root", str(root)]) == 1
    err = capsys.readouterr().err
    assert "kotoscope-extra" in err
    assert "9.9.9" in err


def test_tag_mismatch(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = make_repo(tmp_path / "repo", changelog="## [0.1.0]\n")
    assert main(["--root", str(root), "--tag", "v0.2.0"]) == 1
    err = capsys.readouterr().err
    assert "v0.2.0" in err
    assert "v0.1.0" in err


def test_tag_without_v_prefix_is_error(tmp_path: Path) -> None:
    root = make_repo(tmp_path / "repo", changelog="## [0.1.0]\n")
    assert main(["--root", str(root), "--tag", "0.1.0"]) == 1


def test_tag_requires_changelog(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = make_repo(tmp_path / "repo")
    assert main(["--root", str(root), "--tag", "v0.1.0"]) == 1
    assert "CHANGELOG.md" in capsys.readouterr().err


def test_require_changelog_flag(tmp_path: Path) -> None:
    root = make_repo(tmp_path / "repo")
    assert main(["--root", str(root), "--require-changelog"]) == 1


def test_changelog_without_entry_required(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path / "repo", changelog="# Changelog\n\n## [0.0.9]\n## 0.1.0-rc.1\n")
    assert main(["--root", str(root), "--require-changelog"]) == 1
    assert "CHANGELOG.md" in capsys.readouterr().err


def test_changelog_without_entry_not_required_warns(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = make_repo(tmp_path / "repo", changelog="# Changelog\n\n## [0.0.9]\n")
    assert main(["--root", str(root)]) == 0
    captured = capsys.readouterr()
    assert captured.out.strip() == "0.1.0"
    assert "warning" in captured.err


def test_changelog_heading_must_be_level_two(tmp_path: Path) -> None:
    root = make_repo(tmp_path / "repo", changelog="### [0.1.0]\n")
    assert main(["--root", str(root), "--require-changelog"]) == 1


def test_all_errors_are_reported(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    crates = {"a": CRATE_LITERAL.format(name="a", version="0.3.0")}
    root = make_repo(tmp_path / "repo", dep_version="0.0.1", crates=crates)
    assert main(["--root", str(root), "--tag", "v9.9.9"]) == 1
    err = capsys.readouterr().err
    assert "crates/a/Cargo.toml" in err
    assert "kotoscope-core" in err
    assert "v9.9.9" in err
    assert "CHANGELOG.md" in err


def test_github_annotations(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    crates = {"a": CRATE_LITERAL.format(name="a", version="0.3.0")}
    root = make_repo(tmp_path / "repo", crates=crates)
    assert main(["--root", str(root)]) == 1
    err = capsys.readouterr().err
    assert "::error file=crates/a/Cargo.toml,line=4::" in err
    assert "::warning file=CHANGELOG.md::" in err


def test_module_entrypoint(tmp_path: Path) -> None:
    root = make_repo(tmp_path / "repo", changelog="## 0.1.0\n")
    result = subprocess.run(
        [sys.executable, "-m", "kotoscope_tools.check_version", "--root", str(root)],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0
    assert result.stdout.strip() == "0.1.0"
    assert check_version.__doc__
