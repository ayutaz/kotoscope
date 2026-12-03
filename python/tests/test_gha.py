"""Tests for kotoscope_tools._gha."""

from __future__ import annotations

from pathlib import Path

import pytest

from kotoscope_tools import _gha


def test_error_plain(capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    _gha.error("bad thing", "a/b.md", 3)
    err = capsys.readouterr().err
    assert err == "a/b.md:3: bad thing\n"


def test_error_without_line_or_path(
    capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    _gha.error("x", "a.md")
    _gha.error("y")
    assert capsys.readouterr().err == "a.md: x\ny\n"


def test_warning_plain_has_label(
    capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    _gha.warning("hmm", "a.md", 1)
    assert capsys.readouterr().err == "a.md:1: warning: hmm\n"


def test_annotations_in_github_actions(
    capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    _gha.error("50% bad\nnext", "dir/a,b.md", 7)
    _gha.warning("w")
    err = capsys.readouterr().err.splitlines()
    assert err[0] == "dir/a,b.md:7: 50% bad"
    assert err[2] == "::error file=dir/a%2Cb.md,line=7::50%25 bad%0Anext"
    assert err[-1] == "::warning::w"


def test_github_actions_false_value(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "false")
    assert not _gha.in_github_actions()
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert _gha.in_github_actions()


def test_append_text(tmp_path: Path) -> None:
    target = tmp_path / "sub" / "summary.md"
    _gha.append_text(target, "one")
    _gha.append_text(target, "two\n")
    assert target.read_text(encoding="utf-8") == "one\ntwo\n"


def test_display_path(tmp_path: Path) -> None:
    assert _gha.display_path(tmp_path / "a" / "b.md", tmp_path) == "a/b.md"
    other = Path("/elsewhere/x.md")
    assert _gha.display_path(other, tmp_path) == "/elsewhere/x.md"
    assert _gha.display_path(Path("rel/x.md")) == "rel/x.md"
